use super::*;
use ferry_core::{Picture, Print, SecretKey, format::File};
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
/// Chapters that are already on somebody's disk say exactly this. If it has to change, accept this one too in `room`, or they
/// can never leave to make room.
#[test]
fn what_ferry_writes_in_a_file_stays_the_same() {
    let (kind, whole) = (Picture::Png.into(), None);
    let page = File { print: Print::of(b"a"), kind, bytes: 1, wide: None, tall: None, alt: None, whole };
    let said = format::About {
        name: Some("Salt & iron".into()),
        chapter: Some("10.5".into()),
        volume: Some(2),
        maker: Some("Bo".into()),
        lang: Some("en".into()),
        way: Some("rtl".into()),
        date: Some("2026-03".into()),
        blurb: Some("A garden.".into()),
        also: Some(vec!["Night Garden".into()]),
        people: Some(vec!["Ann".into(), "Cy".into()]),
        tags: Some(vec!["Quiet".into()]),
    };
    let mut list = format::Release {
        by: SecretKey::from_bytes([[7; 32]; 2]).public(),
        title: "One".into(),
        number: 1,
        replaces: None,
        note: None,
        was: None,
        docks: vec![],
        files: vec![page],
        about: None,
    };
    let start = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo>";
    assert_eq!(inside(&list, "One"), format!("{start}<Title>One</Title><PageCount>1</PageCount></ComicInfo>"));
    list.about = Some(said);
    let all = "<Title>Salt &#38; iron</Title><Series>Night Garden</Series><Number>10.5</Number><Volume>2</Volume>\
        <Summary>A garden.</Summary><Year>2026</Year><Month>3</Month><Writer>Ann, Cy</Writer><Translator>Bo</Translator>\
        <Tags>Quiet</Tags><PageCount>1</PageCount><LanguageISO>en</LanguageISO><Manga>YesAndRightToLeft</Manga>";
    assert_eq!(inside(&list, "One"), format!("{start}{all}</ComicInfo>"));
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
#[test]
fn a_signed_one_is_a_strangers_too() {
    let tricks = |s: &str| Some(s.to_string());
    let got = signed(&format::About {
        name: tricks("One\u{1b}[2J\ntwo"),
        lang: tricks("xx"),
        way: tricks("up"),
        date: tricks("2026-13-1"),
        volume: Some(u64::MAX),
        blurb: Some("a\u{7}\nb".repeat(9000)),
        maker: Some("x".repeat(201)),
        tags: Some(vec!["t".into(); 100_000]),
        people: Some((0..100_000).map(|n| n.to_string()).collect()),
        ..format::About::default()
    });
    assert_eq!([&*got.title, &*got.lang, &*got.date, &*got.maker], ["One [2J two", "", "2026", ""]);
    assert!(got.names.len() <= 64 && got.blurb.len() <= 5000 && !got.blurb.contains('\u{7}'));
    assert!(!got.leftward && got.volume.is_none());
    assert_eq!(About::default().to_sign(), None);
}
proptest! {
    /// Signing it and reading that back changes nothing, so a copy of a copy still knows what the first one did.
    #[test]
    fn nothing_is_lost_by_signing(fields in prop::collection::vec(("(Title|Series|LocalizedSeries|Writer|Translator|Tags|Number|Volume|LanguageISO|Year|Month|Day|Summary|Manga)", "(\\PC{0,12}|[0-9]{1,4}|en|pt-BR|YesAndRightToLeft|Ann, Bo|a\n b)"), 0..80)) {
        let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;");
        let xml: String = fields.iter().map(|(name, said)| format!("<{name}>{}</{name}>", safe(said))).collect();
        let about = read(format!("<ComicInfo>{xml}</ComicInfo>").as_bytes());
        prop_assert_eq!(&about.to_sign().map(|s| signed(&s)).unwrap_or_default(), &about);
        prop_assert_eq!(&read(about.write(3).as_bytes()), &about);
    }
    #[test]
    fn anything_at_all_is_fine(raw in prop::collection::vec(any::<u8>(), 0..300), text in "(<ComicInfo>)?(<(Title|Tags)>|</?[a-zA-Z]{1,9}/?>|&[a-z#0-9]{1,5};|\\PC){0,40}") {
        read(&raw);
        prop_assert!(read(text.as_bytes()).names.len() <= 64);
    }
}
