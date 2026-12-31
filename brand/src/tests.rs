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
