use super::*;
use proptest::prelude::*;

#[test]
fn it_reads_what_comic_programs_write() {
    let got = read("\u{feff}<?xml version=\"1.0\"?><ComicInfo xmlns:xsd=\"x\"><Title>Salt, and iron</Title><Series>夜の庭</Series><Writer>Ann Lee, Bo</Writer><Penciller>Bo</Penciller><Genre>Quiet &amp; slow,, </Genre><Manga>YesAndRightToLeft</Manga><Summary> A garden.
At night. </Summary><Year>2026</Year><Month>3</Month><Day>99</Day></ComicInfo>".as_bytes());
    let names: Vec<_> = got.names.iter().map(|(k, n)| (*k, n.as_str())).collect();
    let want = [
        (Kind::Work, "Salt, and iron"),
        (Kind::Also, "夜の庭"),
        (Kind::Person, "Ann Lee"),
        (Kind::Person, "Bo"),
        (Kind::Tag, "Quiet & slow"),
    ];
    assert_eq!((names.as_slice(), got.leftward), (want.as_slice(), true));
    assert_eq!([&*got.title, &*got.blurb, &*got.date], ["Salt, and iron", "A garden.\nAt night.", "2026-03"]);
    assert!(!read(b"<ComicInfo><Manga>Yes</Manga></ComicInfo>").leftward, "a manga can be printed left to right");
    assert!(is("ComicInfo.xml") && is("a/comicinfo.XML") && !is("ComicInfo.xml.png"));
}
#[test]
fn a_nasty_one_costs_nothing() {
    let bomb =
        "<!DOCTYPE a [<!ENTITY b \"bbbbbbbb\"><!ENTITY c \"&b;&b;&b;&b;\">]><ComicInfo><Title>&c;</Title></ComicInfo>";
    let deep = "<a>".repeat(200_000);
    let many = format!("<ComicInfo>{}</ComicInfo>", "<Title>x</Title>".repeat(50_000));
    let long = format!("<ComicInfo><Title>{}</Title></ComicInfo>", "x".repeat(300));
    for nasty in [bomb, &deep, &many, &long, "", "<ComicInfo>"] {
        assert_eq!(read(nasty.as_bytes()), About::default());
    }
}
proptest! {
    #[test]
    fn anything_at_all_is_fine(raw in prop::collection::vec(any::<u8>(), 0..300), text in "(<ComicInfo>)?(<(Title|Tags)>|</?[a-zA-Z]{1,9}/?>|&[a-z#0-9]{1,5};|\\PC){0,40}") {
        read(&raw);
        prop_assert!(read(text.as_bytes()).names.len() <= 64);
    }
}
