//! Everything you kept, as files you can read without Ferry: one of Markdown for each series, in a folder you choose.
//!
//! What you drew is a picture beside them, in `Drawings`.
//!
//! They're copies. What you kept is still in `yours.db`, so a file that's lost comes back the next time.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    disk, portable,
    reading::notes::Body,
    shelf::{Adrift, Shelf, Work},
    whoami,
};
use ferry_core::{Print, picture::Size};
use files::Want;
use serde_json::json;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};

mod drawing;
mod files;
mod page;

pub(crate) const NOTEBOOK: Action = Action {
    name: "notebook",
    says: "Write everything you starred, highlighted and wrote as Markdown, one file for each series, with your drawings beside them. A file you change is yours, and Ferry leaves it alone",
    needs: &[
        Need { name: "to", kind: Kind::Text, must: true, says: "The folder to write in. Not the one with your comics" },
        may("over", Kind::Yes, "Take over the files another device of yours writes there"),
    ],
    does: Does::Changes,
    run: notebook,
};

/// More than anybody keeps. A database has no larger number of rows.
const EVERY: usize = i64::MAX as usize;

#[derive(Default)]
struct Page {
    star: bool,
    print: Option<Print>,
    size: Option<Size>,
    notes: Vec<Body>,
    /// What the file with your drawing is called.
    drawing: Option<String>,
}
impl Page {
    fn drawn(&self) -> bool {
        self.notes.iter().any(|body| !body.line.is_empty())
    }
}
#[derive(Default)]
struct Chapter {
    /// The same number on every device.
    about: Vec<u8>,
    label: String,
    link: Option<String>,
    /// Where it is among the others. One that isn't here comes last.
    spot: (bool, Vec<u8>),
    star: bool,
    pages: BTreeMap<u32, Page>,
}
impl Chapter {
    fn star(&mut self, page: u32, print: Option<Print>) {
        if page == 0 {
            self.star = true;
            return;
        }
        let page = self.pages.entry(page).or_default();
        page.star = true;
        page.print = print;
    }
    fn note(&mut self, page: u32, print: Option<Print>, body: Body) {
        let page = self.pages.entry(page).or_default();
        page.print = print;
        page.notes.push(body);
    }
}
struct Book {
    id: String,
    title: String,
    chapters: Vec<Chapter>,
}
/// The chapters on this shelf that you kept something in.
#[derive(Default)]
struct Here(HashMap<Vec<u8>, (Work, Chapter)>);
impl Here {
    fn at(&mut self, work: Work) -> &mut Chapter {
        &mut self.0.entry(Shelf::number_of(&work).to_vec()).or_insert_with(|| (work, Chapter::default())).1
    }
}
fn into(books: &mut Vec<Book>, id: &str, title: &str, chapter: Chapter) {
    // Another device may have known a chapter that's gone by another id.
    let at =
        books.iter().position(|b| b.id == id).or_else(|| books.iter().position(|b| chapter.spot.0 && b.title == title));
    if let Some(book) = at.and_then(|at| books.get_mut(at)) {
        book.chapters.push(chapter);
    } else {
        books.push(Book { id: id.into(), title: title.into(), chapters: vec![chapter] });
    }
}

/// Everything you kept, by series.
fn gather(shelf: &Shelf) -> R<Vec<Book>> {
    let (mut here, mut books, mut names) = (Here::default(), vec![], vec![]);
    // A newer version of a chapter has the same ones, so they aren't written again for the version that's gone.
    let (mut starred, mut noted) = (HashSet::new(), HashSet::new());
    for mark in shelf.marks(i64::MAX, EVERY)? {
        starred.extend(mark.cursor.split(':').next().and_then(|at| at.parse::<i64>().ok()));
        here.at(mark.work).star(mark.page, Some(mark.print));
    }
    for found in shelf.jots("", EVERY, None, |_, _, _| true)?.into_iter().rev() {
        noted.insert(found.note.id);
        if let Some(body) = Body::read(&found.note.body) {
            here.at(found.work).note(found.note.page, Some(found.print), body);
        }
    }
    for (work, mut chapter) in here.0.into_values() {
        let Some(series) = shelf.series_of(work.id)? else { continue };
        let id = Print::of(&series.place).to_string().chars().take(16).collect::<String>();
        chapter.about = Shelf::number_of(&work).to_vec();
        if chapter.pages.values().any(Page::drawn) {
            let sizes = shelf.pages_of(work.id)?;
            for (n, page) in &mut chapter.pages {
                page.size = sizes.get(usize::try_from(*n)? - 1).map(|found| found.size);
            }
        }
        chapter.label.clone_from(&work.label);
        chapter.spot.1.clone_from(&work.spot);
        chapter.link = work.release.map(|release| portable::link(shelf, &release)).transpose()?.flatten();
        names.push((format!("{id}\n{}\n{}", series.title, work.label), work));
        into(&mut books, &id, &series.title, chapter);
    }
    for gone in shelf.adrift()? {
        adrift(&mut books, gone, &starred, &noted);
    }
    for book in &mut books {
        book.chapters.sort_by(|a, b| (&a.spot, &a.label).cmp(&(&b.spot, &b.label)));
    }
    books.sort_by(|a, b| (&a.title, &a.id).cmp(&(&b.title, &b.id)));
    shelf.name_kept(names.iter().map(|(name, work)| (work, name.as_str())))?;
    Ok(books)
}
fn adrift(books: &mut Vec<Book>, gone: Adrift, starred: &HashSet<i64>, noted: &HashSet<i64>) {
    let mut chapter = Chapter { spot: (true, gone.about.clone()), about: gone.about, ..Chapter::default() };
    for (page, _) in gone.stars.iter().filter(|(_, at)| !starred.contains(at)) {
        chapter.star(*page, None);
    }
    for note in gone.notes.iter().filter(|note| !noted.contains(&note.id)) {
        if let Some(body) = Body::read(&note.body) {
            chapter.note(note.page, None, body);
        }
    }
    if !chapter.star && chapter.pages.is_empty() {
        return;
    }
    let named = gone.named.unwrap_or_default();
    let mut parts = named.splitn(3, '\n');
    if let (Some(id), Some(title), Some(label)) = (parts.next(), parts.next(), parts.next()) {
        chapter.label = label.into();
        into(books, id, title, chapter);
    } else {
        chapter.label = "A chapter that isn’t here any more".into();
        into(books, "gone", "No longer on your shelf", chapter);
    }
}

/// Writes the drawings first, because the Markdown says what they're called.
fn draw(books: &mut [Book], dir: &Path, device: &str, over: bool) -> R<files::Done> {
    let mut wants = vec![];
    for book in books.iter() {
        for chapter in &book.chapters {
            wants.extend(chapter.pages.iter().filter_map(|(n, page)| drawing::of(book, chapter, *n, page)));
        }
    }
    let dir = dir.join(drawing::PLACE);
    match fs::symlink_metadata(&dir) {
        Ok(at) if at.is_dir() => {}
        Ok(_) if wants.is_empty() => return Ok(files::Done::default()),
        Ok(_) => {
            return Err(format!("{} isn't a folder. Move it away, so your drawings can go there", dir.display()).into());
        }
        Err(_) if wants.is_empty() => return Ok(files::Done::default()),
        Err(_) => fs::create_dir(&dir)?,
    }
    let done = files::keep(&dir, ".svg", device, &wants, over)?;
    if done.removed > 0 {
        let _ = fs::remove_dir(&dir); // only if nothing's left in it
    }
    let pages = books.iter_mut().flat_map(|book| &mut book.chapters).flat_map(|chapter| chapter.pages.values_mut());
    for (page, name) in pages.filter(|page| page.drawn()).zip(&done.names) {
        page.drawing = Some(name.clone());
    }
    Ok(done)
}
fn notebook(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let to = a.text("to").unwrap_or_default();
    let dir = Path::new(to)
        .canonicalize()
        .ok()
        .filter(|dir| dir.is_dir())
        .ok_or_else(|| format!("I can't find the folder {to}"))?;
    if dir.starts_with(&shelf.root) || dir.starts_with(a.home.canonicalize()?) {
        return Err("Choose a folder that isn't in your comics".into());
    }
    let device = whoami::device(a.home)?;
    let _turn = disk::turn(a.home, "notebook")?;
    let mut books = gather(&shelf)?;
    let drawn = draw(&mut books, &dir, &device, a.yes("over"))?;
    let wants: Vec<Want> = books
        .iter()
        .map(|book| Want {
            id: book.id.clone(),
            title: page::title(book),
            name: files::safe(&book.title),
            text: page::write(book),
        })
        .collect();
    let done = files::keep(&dir, ".md", &device, &wants, a.yes("over"))?;
    let text = match wants.len() {
        0 => "You haven't kept anything yet".into(),
        n => format!("{n} series in {}, {} written now", dir.display(), done.written + drawn.written),
    };
    let data = json!({
        "files": done.names, "drawings": drawn.names, "written": done.written + drawn.written,
        "removed": done.removed + drawn.removed, "theirs": done.theirs + drawn.theirs
    });
    Ok(Answer::new(data, text))
}

#[cfg(test)]
mod tests;
