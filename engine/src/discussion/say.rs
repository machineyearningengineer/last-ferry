//! Saying something about a chapter.
use super::{
    Action, Answer, Asked, Comment, DIR, Does, Folder, GROUP, Kind, Print, R, RELEASE, Thread, Visibility, community,
    disk, fs, list, may, required, signed, tidy,
};

pub(crate) const COMMENT: Action = Action {
    name: "comment",
    says: "Sign a comment in the chosen discussion folder. Anyone with access can read it",
    needs: &[
        GROUP,
        DIR,
        RELEASE,
        required("name", "Choose a name up to 40 characters. Empty is the one you use there already"),
        required("say", "One to 2,000 characters of plain text"),
        may("page", Kind::Number, "Keep covered until this page"),
        may("place", Kind::Text, r#"A position instead of a page, such as {"file":1,"seconds":45}"#),
        may("reply", Kind::Text, "Answer a comment by its id, at the same place"),
        may(
            "once",
            Kind::Text,
            "Anything up to 4,096 characters. Saying it again with the same one answers with the first comment",
        ),
    ],
    does: Does::Keys,
    run: comment,
};
/// Something that's only said once, however often it's sent. Nobody else says it while this is held.
struct Once {
    release: Print,
    at: std::path::PathBuf,
    _turn: fs::File,
}
impl Once {
    fn open(a: &Asked, f: &Folder) -> R<Option<Self>> {
        let Some(once) = a.text("once").filter(|once| !once.is_empty()) else { return Ok(None) };
        if once.chars().count() > 4096 {
            return Err("Use up to 4,096 characters in once".into());
        }
        let release = a.text("release").and_then(Print::read).ok_or("Use a release from shelf")?;
        let dir = f.identity.join("once");
        disk::make(&dir)?;
        let turn = disk::turn(&dir, "say")?;
        let at = dir.join(Print::of(format!("{release} {once}").as_bytes()).to_string());
        Ok(Some(Self { release, at, _turn: turn }))
    }
    /// The comment it became, if that was written and nobody took it back.
    fn found(&self, f: &Folder) -> R<Option<Print>> {
        let id = match fs::read_to_string(&self.at) {
            Ok(id) => Print::read(&id),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        let Some(id) = id else { return Ok(None) };
        let files = f.files(Some(self.release))?.remove(&self.release).unwrap_or_default();
        let t = Thread::load(f, self.release, files)?;
        Ok(t.post(&id).is_ok().then_some(id))
    }
    /// Written down before the comment is, so stopping in between never says it twice.
    fn is(&self, id: Print) -> R<()> {
        disk::secret(&self.at, id.to_string().as_bytes())
    }
}
fn comment(a: &Asked) -> R<Answer> {
    let f = Folder::open(a)?;
    let once = Once::open(a, &f)?;
    if let Some(id) = once.as_ref().map(|once| once.found(&f)).transpose()?.flatten() {
        return Ok(signed(id, disk::key(&f.identity)?.public()));
    }
    let given = a.text("name").filter(|name| !name.is_empty());
    let called = match given {
        Some(name) => tidy::typed(name)?.to_owned(),
        None => f.row.as_ref().map(community::speaks).unwrap_or_default(),
    };
    let say = tidy::typed(a.text("say").unwrap_or_default())?;
    let (t, h, f) = Thread::open(a)?;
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
    let done = t.write(
        &h,
        &f,
        false,
        |id| {
            once.as_ref().map_or(Ok(()), |once| once.is(id))?;
            f.beside(a, t.release, id, None)
        },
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
                name: called.clone(),
                say: say.into(),
            };
            if parent.is_some_and(|p| !post.answers(p)) {
                return Err("A reply stays at the same place".into());
            }
            Ok(post)
        },
    )?;
    if given.is_some() && f.row.as_ref().is_some_and(community::nameless) {
        drop((t, h));
        // The comment is written by now. If the name can't be kept, the next one brings it again.
        let _ = community::name_host(a.home, f.group, &called);
    }
    Ok(done)
}
