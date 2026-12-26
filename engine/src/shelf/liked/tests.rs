//! What you say about a series stays with it, whatever happens to its files and wherever you said it.
use super::super::hidden::tests::Here;
use super::*;

const FILES: &[(&str, &[u32])] = &[("A/1.cbz", &[1, 2]), ("A/2.cbz", &[3, 4]), ("B/1.cbz", &[5, 6])];

impl Here {
    fn liked(&self, name: &str) -> (Option<Rating>, String) {
        let series = self.shelf.series_at(format!("{name}/").as_bytes()).unwrap().unwrap();
        let tags = self.shelf.called(&series).unwrap().into_iter().filter(|(kind, _)| *kind == Kind::Tag);
        (series.rating, tags.map(|(_, tag)| tag).collect::<Vec<_>>().join(" "))
    }
    fn likes(&self, name: &str) {
        let series = self.shelf.series_at(format!("{name}/").as_bytes()).unwrap().unwrap();
        self.shelf.rate(&series, Some(Rating::Loved)).unwrap();
        assert!(self.shelf.tag(&series, "Rainy", false).unwrap());
        assert!(!self.shelf.tag(&series, "rainy", false).unwrap(), "it has it already");
    }
    fn told_all(&self, other: &Here) {
        self.shelf.hear(&other.shelf.facts().unwrap()).unwrap();
    }
}
fn loved() -> (Option<Rating>, String) {
    (Some(Rating::Loved), "Rainy".into())
}

#[test]
fn signing_a_shared_chapter_applies_its_choices_immediately() {
    let here = Here::new(FILES);
    let series = |name: &str| here.shelf.series_at(format!("{name}/").as_bytes()).unwrap().unwrap();
    here.shelf.turn(&series("B"), Some(super::super::Way::Ltr)).unwrap();
    here.shelf.turn(&series("A"), Some(super::super::Way::Rtl)).unwrap();
    here.likes("A");
    here.put("B/2.cbz", &[1, 2]);
    here.shelf.settle().unwrap();
    here.sign();
    assert_eq!(here.shelf.way(&series("B")).unwrap(), Some(super::super::Way::Rtl));
    assert_eq!(here.liked("B"), loved());
}

#[test]
fn it_outlives_the_index_and_the_chapter_it_was_written_on() {
    let here = Here::new(FILES);
    here.likes("A");
    let here = here.again();
    FILES.iter().for_each(|(path, pages)| here.put(path, pages));
    here.sign();
    assert_eq!(here.liked("A"), loved());
    assert_eq!(here.liked("B"), (None, String::new()));
    here.gone("A/1.cbz");
    here.sign();
    assert_eq!(here.liked("A"), loved());
    // The whole of it went, and came back later in other files.
    here.gone("A/2.cbz");
    here.put("A/3.cbz", &[7, 8]);
    here.sign();
    assert_eq!(here.liked("A"), loved());
}

#[test]
fn your_devices_agree() {
    let (desk, phone) = (Here::new(FILES), Here::new(&FILES[1..]));
    desk.likes("A");
    phone.told_all(&desk);
    assert_eq!(phone.liked("A"), loved(), "the phone hasn't got its first chapter");
    let a = phone.shelf.series_at(b"A/").unwrap().unwrap();
    phone.shelf.rate(&a, None).unwrap();
    assert!(phone.shelf.tag(&a, "Rainy", true).unwrap());
    desk.told_all(&phone);
    assert_eq!(desk.liked("A"), (None, String::new()), "what you did last counts");
    // Another folder, but the same chapters.
    let other = Here::new(&[("Else/1.cbz", &[1, 2])]);
    desk.likes("A");
    other.told_all(&desk);
    assert_eq!(other.liked("Else"), loved());
}

#[test]
fn two_with_one_name_are_told_apart() {
    let here = Here::new(&[("x/A/1.cbz", &[1]), ("y/A/1.cbz", &[2])]);
    here.likes("x/A");
    here.shelf.settle().unwrap();
    assert_eq!((here.liked("x/A"), here.liked("y/A")), (loved(), (None, String::new())));
    let there = Here::new(&[("x/A/1.cbz", &[1]), ("y/A/1.cbz", &[2])]);
    there.told_all(&here);
    assert_eq!((there.liked("x/A"), there.liked("y/A")), (loved(), (None, String::new())));
}

#[test]
fn a_comic_in_one_file_keeps_it_when_the_file_is_fixed() {
    let here = Here::new(&[("Lone.cbz", &[1, 2, 3])]);
    let all = |here: &Here| here.shelf.series(&[], 9).unwrap();
    here.shelf.rate(&all(&here)[0], Some(Rating::Loved)).unwrap();
    here.put("Lone.cbz", &[1, 9, 3]);
    here.sign();
    assert_eq!(all(&here).iter().map(|s| s.rating).collect::<Vec<_>>(), [Some(Rating::Loved)]);
}

#[test]
fn a_tag_is_a_few_plain_words() {
    assert_eq!(tag("  rainy \n days ").as_deref(), Some("rainy days"));
    assert_eq!(tag("夜").as_deref(), Some("夜"));
    let long = "a".repeat(LONG + 1);
    assert!(["", "?", "a,b", long.as_str()].into_iter().all(|said| tag(said).is_none()));
    assert_eq!(number(&fold("Café")), number(&fold("cafe")));
}

#[test]
fn your_corrections_and_resets_travel_between_devices() {
    let (desk, phone) = (Here::new(FILES), Here::new(FILES));
    let series = desk.shelf.series_at(b"A/").unwrap().unwrap();
    let release = desk
        .shelf
        .works(&[], 20)
        .unwrap()
        .into_iter()
        .find(|w| w.series.as_deref() == Some("A"))
        .unwrap()
        .release
        .unwrap();
    let same = desk.shelf.work_of(&release).unwrap().unwrap().same().unwrap();
    let set = |here: &Here, name, chapter, number| {
        let change = here.shelf.begin().unwrap();
        let series = here.shelf.series_at(b"A/").unwrap().unwrap();
        here.shelf.rename(&series, name).unwrap();
        here.shelf.say(same.as_bytes(), "retitle", chapter).unwrap();
        here.shelf.say(same.as_bytes(), "renumber", number).unwrap();
        change.commit().unwrap();
    };
    let before = desk.shelf.work_of(&release).unwrap().unwrap();
    set(&desk, "Our series", "Arrival", "7");
    phone.told_all(&desk);
    assert_eq!(phone.shelf.series_at(b"A/").unwrap().unwrap().display(), "Our series");
    let seen = phone.shelf.work_of(&release).unwrap().unwrap();
    assert_eq!(seen.name, "Arrival");
    assert_eq!(seen.label, "Chapter 7");
    set(&phone, "", "", "");
    desk.told_all(&phone);
    assert_eq!(desk.shelf.series_at(b"A/").unwrap().unwrap().display(), series.title);
    let after = desk.shelf.work_of(&release).unwrap().unwrap();
    assert_eq!((after.label, after.name, after.spot), (before.label, before.name, before.spot));
}
