#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::*;

fn wear(json: &str) -> Result<Worn, String> {
    Theme::read(json)?.wear(&Look::ours()?)
}
fn why(json: &str) -> String {
    wear(json).unwrap_err()
}

#[test]
fn every_theme_ferry_comes_with_is_allowed_and_ours_is_unchanged() {
    let (look, all) = (Look::ours().unwrap(), Theme::built_in().unwrap());
    let worn: Vec<Worn> = all.iter().map(|t| t.wear(&look).unwrap()).collect();
    assert_eq!((&worn[0].light, &worn[0].dark, &worn[0].corner), (&look.side(false), &look.side(true), &look.corner));
    for w in &worn {
        assert_eq!(w.light.len(), look.colour.len(), "{}", w.name);
        assert!(serde_json::to_string(&w).unwrap().len() < 1200);
    }
    // Writing a theme out and reading it back changes nothing, so it can be passed on.
    assert!(all.iter().all(|t| Theme::read(&serde_json::to_string(t).unwrap()).as_ref() == Ok(t)));
}

#[test]
fn a_few_colours_are_enough_and_any_of_them_can_be_chosen() {
    let sea = wear(r##"{"name": "Sea", "dark": {"bg": "#001122", "ink": "#DDEEFF"}}"##).unwrap();
    assert_eq!((&*sea.dark["ink"], &*sea.dark["night"], &*sea.light["night"]), ("#ddeeff", "#001122", "#001122"));
    assert_eq!(sea.light["bg"], Look::ours().unwrap().colour["bg"].light);
    let lamp = wear(r##"{"name": "Blue", "light": {"lamp": "#8fb8ff"}}"##).unwrap();
    assert_eq!(lamp.light["panel"], Look::ours().unwrap().colour["panel"].light);
    assert_eq!(wear(r##"{"name": "x", "light": {"rule": "#123456"}}"##).unwrap().light["rule"], "#123456");
}

/// Whatever somebody picks, what comes out is readable or is refused with a reason.
#[test]
fn no_choice_of_colours_gets_past_the_rules() {
    let look = Look::ours().unwrap();
    let (mut worn, mut seed) = (0, 7u32);
    let mut hex = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        format!("#{:06x}", seed >> 8)
    };
    for _ in 0..5000 {
        let json =
            format!(r#"{{"name": "x", "light": {{"bg": "{}", "ink": "{}", "lamp": "{}"}}}}"#, hex(), hex(), hex());
        let Ok(w) = wear(&json) else { continue };
        worn += 1;
        for (words, behind) in &look.reads {
            assert!(contrast(&w.light[words], &w.light[behind]).unwrap() >= CONTRAST, "{words} on {behind}: {json}");
        }
        assert!(look.apart.iter().all(|(a, b)| apart(&w.light[a], &w.light[b]).unwrap() >= APART), "{json}");
    }
    assert!(worn > 100, "{worn} were allowed");
}

#[test]
fn two_colours_make_a_whole_theme_by_day_and_by_night() {
    let sea = wear(r##"{"name": "Sea", "paper": "#E6F0F5", "ink": "#0a2233"}"##).unwrap();
    assert_eq!((&*sea.light["bg"], &*sea.light["ink"]), ("#e6f0f5", "#0a2233"));
    assert_eq!((&*sea.dark["bg"], &*sea.dark["ink"]), ("#0a2233", "#e6f0f5"));
    // Flat, with our own lamp, and the same night behind what floats over a picture at any time of day.
    assert_eq!((&sea.light["panel"], &*sea.light["lamp"]), (&sea.light["bg"], "#ffc845"));
    assert_eq!((&sea.light["night"], &sea.light["pale"]), (&sea.dark["bg"], &sea.dark["ink"]));
    // The other way round is the same theme, and anything more you choose is kept.
    let turned = wear(r##"{"name": "Sea", "paper": "#0a2233", "ink": "#e6f0f5"}"##).unwrap();
    assert_eq!(turned, sea);
    let mine = r##"{"name": "x", "paper": "#e6f0f5", "ink": "#0a2233", "light": {"lamp": "#5fd0c0"}}"##;
    assert_eq!(wear(mine).unwrap().light["lamp"], "#5fd0c0");
}

#[test]
fn two_colours_that_cannot_be_read_are_refused_in_their_own_words() {
    let close = why(r##"{"name": "Fog", "paper": "#dddddd", "ink": "#999999"}"##);
    assert!(close.contains("words in this ink can't be read on this paper") && close.contains("2.0 to 1"), "{close}");
    // These can be read, and nothing else could be.
    let dim = why(r##"{"name": "x", "paper": "#3b8562", "ink": "#000008"}"##);
    assert!(dim.contains("too little between these two"), "{dim}");
    assert!(why(r##"{"name": "x", "paper": "#ffffff"}"##).contains("both paper and ink"));
    assert!(why(r##"{"name": "x", "paper": "white", "ink": "#000000"}"##).contains("paper is “white”"));
}

/// Two colours somebody can read make a theme. What goes with them is moved until it works, by day and by night.
#[test]
fn any_two_colours_that_can_be_read_work() {
    let look = Look::ours().unwrap();
    let (mut worn, mut refused, mut seed) = (0, 0, 11u32);
    let mut hex = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        format!("#{:06x}", seed >> 8)
    };
    // Only just enough, paper the colour of the lamp or of an alarm, and then whatever comes.
    let hard = [("#ffffff", "#767676"), ("#ffc845", "#000000"), ("#ff9b87", "#3a0000"), ("#ffffff", "#b3341f")];
    let hard = hard.map(|(a, b)| (a.to_string(), b.to_string()));
    for (paper, ink) in hard.into_iter().chain((0..5000).map(|_| (hex(), hex()))) {
        if contrast(&paper, &ink).unwrap() < CONTRAST {
            continue;
        }
        let json = format!(r#"{{"name": "x", "paper": "{paper}", "ink": "{ink}"}}"#);
        let w = match wear(&json) {
            Ok(w) => w,
            Err(why) => {
                assert!(why.contains("too little between these two"), "{json}: {why}");
                refused += 1;
                continue;
            }
        };
        worn += 1;
        for side in [&w.light, &w.dark] {
            assert_eq!(side.len(), look.colour.len());
            look.fair(side).unwrap();
        }
    }
    // A page so dim that only black shows on it leaves no room for a warning. Hardly any are like that.
    assert!(worn > 500 && refused * 100 < worn, "{worn} were worn and {refused} refused");
}

#[test]
fn a_theme_cannot_hide_what_a_mark_means() {
    let faint = r##"{"name": "x", "light": {"sub": "#cccccc"}}"##;
    assert!(why(faint).contains("light: sub on bg is 1.4 to 1"), "{}", why(faint));
    // Damage that looks like any other words, or a lamp nobody can see is lit.
    assert!(why(r##"{"name": "x", "light": {"alarm": "#525c5a"}}"##).contains("alarm looks too much like sub"));
    assert!(why(r##"{"name": "x", "dark": {"lamp": "#e9eeed"}}"##).contains("lamp looks too much like ink"));
    assert!(why(r##"{"name": "x", "light": {"lamp": "#203040"}}"##).contains("lamp on night"));
    assert!(
        why(r##"{"name": "x", "dark": {"bg": "#ffffff", "ink": "#000000"}}"##).contains("light words on a dark page")
    );
}

#[test]
fn a_file_that_is_not_a_theme_is_refused_in_words() {
    assert!(why("nonsense").contains("isn't a theme"));
    assert!(why(r#"{"name": " "}"#).contains("needs a name"));
    assert!(why(&format!(r#"{{"name": "{}"}}"#, "x".repeat(9000))).contains("too long"));
    assert!(why(r#"{"name": "x", "script": "alert(1)"}"#).contains("script"));
    assert!(why(r##"{"name": "x", "light": {"sea": "#123456"}}"##).contains("Use alarm, bg"));
    assert!(why(r##"{"name": "x", "light": {"bg": "red;} body{"}}"##).contains("Write it like"));
    assert!(why(r#"{"name": "x", "corner": {"cover": 90}}"#).contains("The most is 28"));
    assert!(why(r#"{"name": "x", "lettering": "https://a.b/c.ttf"}"#).contains("serif"));
}
