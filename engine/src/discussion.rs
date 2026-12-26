//! Signed chapter discussions in a folder the readers choose separately from their books.
mod govern;
mod inbox;
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    disk,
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
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const fn required(name: &'static str, says: &'static str) -> Need {
    Need { name, kind: Kind::Text, must: true, says }
}
const GROUP: Need = required("group", "The public key of the community, such as the publisher");
const DIR: Need = required("discussion", "An existing discussion folder, separate from your books and private data");
const RELEASE: Need = required("release", "The release from shelf");
pub(crate) const COMMENTS: Action = Action {
    name: "comments",
    says: "Read a chapter discussion. Comments beyond your page stay covered",
    needs: &[
        GROUP,
        DIR,
        RELEASE,
        may("review", Kind::Yes, "Include waiting and hidden comments as a moderator"),
        may("top", Kind::Yes, "Most votes first"),
        may("reveal", Kind::Yes, "Show spoilers too"),
    ],
    does: Does::Keys,
    run: comments,
};
pub(crate) const COMMENT: Action = Action {
    name: "comment",
    says: "Sign a comment in the chosen discussion folder. Anyone with access can read it",
    needs: &[
        GROUP,
        DIR,
        RELEASE,
        required("name", "Choose a name up to 40 characters"),
        required("say", "One to 2,000 characters of plain text"),
        may("page", Kind::Number, "Keep covered until this page"),
        may("reply", Kind::Text, "Answer a comment by its id, on the same page"),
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
struct Thread {
    dir: PathBuf,
    identity: PathBuf,
    group: PublicKey,
    release: Print,
    posts: BTreeMap<Print, Comment>,
    votes: BTreeSet<(Print, PublicKey)>,
    removed: BTreeSet<Print>,
    ignored: usize,
    count: usize,
}

fn data(path: &Path) -> R<Vec<u8>> {
    let mut bytes = vec![];
    fs::File::open(path)?.take(Comment::MOST + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > Comment::MOST {
        return Err("The comment is too long".into());
    }
    Ok(bytes)
}
struct Folder {
    group: PublicKey,
    dir: PathBuf,
    identity: PathBuf,
}
impl Folder {
    fn open(a: &Asked) -> R<Self> {
        let group = a.text("group").and_then(PublicKey::read).ok_or("Use the community’s public key")?;
        let dir = Path::new(a.text("discussion").filter(|s| !s.is_empty()).ok_or("Choose a discussion folder")?)
            .canonicalize()?;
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
        Ok(Self { group, dir, identity })
    }
    fn files(&self, only: Option<Print>) -> R<BTreeMap<Print, Vec<PathBuf>>> {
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
            if only.is_some_and(|r| r != release) || !entry.file_type()?.is_file() {
                continue;
            }
            let batch = files.entry(release).or_default();
            if batch.len() >= 4096 {
                return Err(
                    "More than 4,096 messages for this chapter. Split the discussion into smaller folders".into()
                );
            }
            batch.push(entry.path());
        }
        Ok(files)
    }
}
impl Thread {
    fn open(a: &Asked) -> R<(Self, History)> {
        let release = a.text("release").and_then(Print::read).ok_or("Use a release from shelf")?;
        let folder = Folder::open(a)?;
        let files = folder.files(Some(release))?.remove(&release).unwrap_or_default();
        let h = History::read(&folder)?;
        Ok((Self::load(&folder, release, files)?, h))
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
            count: files.len(),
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
    fn write<L: List>(&self, make: impl FnOnce(PublicKey, u64) -> R<L>) -> R<Answer> {
        if self.count >= 4096 {
            return Err("This chapter has reached its 4,096 message limit".into());
        }
        let key = disk::key(&self.identity)?;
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
        disk::secret(&self.dir.join(format!("{}-{id}.comment", self.release)), &raw)?;
        Ok(Answer::new(json!({"id":id,"by":key.public()}), format!("Signed {id}")))
    }
}
fn comment(a: &Asked) -> R<Answer> {
    let (t, h) = Thread::open(a)?;
    let reply = a.text("reply").map(|s| Print::read(s).ok_or("Use an id from comments")).transpose()?;
    let parent = reply.as_ref().map(|id| t.post(id)).transpose()?;
    let page = a.number("page").or_else(|| parent.and_then(|p| p.page));
    if let Some(n) = page
        && let Some(w) = a.shelf()?.work_of(&t.release)?
        && n > w.pages
    {
        return Err("There's no such page".into());
    }
    t.write(|by, number| {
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
            place: parent.and_then(|p| p.place.clone()),
            pass: None,
            name: a.text("name").unwrap_or_default().into(),
            say: a.text("say").unwrap_or_default().into(),
        };
        if parent.is_some_and(|p| !post.answers(p)) {
            return Err("A reply stays on the same page".into());
        }
        Ok(post)
    })
}
fn respond(a: &Asked) -> R<Answer> {
    let (t, h) = Thread::open(a)?;
    let comment = a.text("comment").and_then(Print::read).ok_or("Use an id from comments")?;
    let post = t.post(&comment)?;
    t.write(|by, number| {
        let action = a.text("action").unwrap_or_default().to_owned();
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
    })
}
fn comments(a: &Asked) -> R<Answer> {
    let (t, h) = Thread::open(a)?;
    let review = a.yes("review");
    if review && !govern::existing(&t.identity).is_ok_and(|k| h.policy.can_review(k.public())) {
        return Err("Only a moderator can review comments".into());
    }
    let through = a
        .shelf()?
        .work_of(&t.release)?
        .map_or(0, |w| if w.at.done { w.pages } else { u64::from(w.at.page.unwrap_or(0)) });
    let mut covered = 0;
    let mut rows = vec![];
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
        rows.push((totals.get(id).copied().unwrap_or(0), id, p, state));
    }
    if a.yes("top") {
        rows.sort_by_key(|row| std::cmp::Reverse(row.0));
    }
    let mut text = String::new();
    let mut out = vec![];
    for (votes, id, p, state) in rows {
        if review {
            writeln!(text, "{state}")?;
        }
        if let Some(page) = p.page {
            writeln!(text, "Page {page}")?;
        }
        if let Some(reply) = p.reply {
            writeln!(text, "Reply to {reply}")?;
        }
        writeln!(text, "{} · {} · {votes} votes\n{}\n{id}", p.name, p.by, p.say)?;
        out.push(json!({"id":id,"by":p.by,"name":p.name,"say":p.say,"page":p.page,"place":p.place,"reply":p.reply,"votes":votes,"state":state}));
    }
    if out.is_empty() {
        text.push_str("No visible comments yet\n");
    }
    if covered > 0 {
        writeln!(text, "{covered} covered until you read further")?;
    }
    if t.ignored > 0 {
        writeln!(text, "{} messages could not be verified here", t.ignored)?;
    }
    Ok(Answer::new(json!({"comments":out,"covered":covered,"ignored":t.ignored}), text.trim_end().into()))
}
