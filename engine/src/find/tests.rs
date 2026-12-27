use super::*;
use proptest::prelude::*;

/// Words in the scripts people read comics in, so a random test spends its time where it matters.
fn name() -> impl Strategy<Value = String> {
    let word = "[a-zA-Z0-9]{1,8}|[đêơưạảấ]{1,5}|[ア-ヶぁ-ん一-龥゛]{1,6}|[가-힣]{1,5}|[ก-๎]{1,8}|[ا-ي\u{64b}-\u{652}]{1,6}|[अ-ह\u{93e}-\u{94d}]{1,6}|[а-яЁß’'&!-]{1,8}|\\PC{1,4}";
    prop::collection::vec(word, 1..5).prop_map(|w| w.join(" "))
}

proptest! {
    #[test]
    fn slips_are_counted_right(word in "[a-e]{1,7}", at in 0..7usize, letter in "[a-e]") {
        let count = |a: &str, b: &str| slips(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>());
        let at = at % word.len();
        let missing = [&word[..at], &word[at + 1..]].concat();
        let wrong = [&word[..at], &letter, &word[at + 1..]].concat();
        prop_assert_eq!(count(&word, &word), 0);
        prop_assert_eq!(count(&word, &missing), 1);
        prop_assert_eq!(count(&missing, &word), 1);
        prop_assert_eq!(count(&word, &wrong), usize::from(word != wrong));
        if at > 0 {
            let swapped = [&word[..at - 1], &word[at..=at], &word[at - 1..at], &word[at + 1..]].concat();
            prop_assert_eq!(count(&word, &swapped), usize::from(word != swapped));
        }
    }
    #[test]
    fn folding_twice_changes_nothing(name in name()) {
        let once = fold(&name);
        prop_assert_eq!(fold(&once), once);
    }
    /// The index is asked for pieces, and `fit` looks at the letters. If they ever disagreed, a name would go missing.
    #[test]
    fn the_index_never_misses_a_name_that_fits(name in name(), from in 0..12usize, long in 1..12usize) {
        let name = fold(&name);
        let part: String = name.chars().skip(from).take(long).collect();
        let part = part.trim();
        if part.is_empty() {
            // It started past the end, or landed on a space.
        } else if fit(part, &name).is_some() {
            prop_assert!(needed(part).is_subset(&pieces(&name)), "{part:?} in {name:?}");
        } else {
            let plain = |w: &str| w.len() == 1;
            prop_assert!(part.split(' ').any(plain), "{part:?} is in {name:?} and wasn't found");
        }
    }
    #[test]
    fn better_fits_come_first(name in name()) {
        let name = fold(&name);
        if name.is_empty() {
            return Ok(());
        }
        prop_assert_eq!(fit(&name, &name), Some(Fit::Whole));
        prop_assert_eq!(fit(&name, &format!("{name} 2")), Some(Fit::Begins));
        // "t" begins "the t" as well, so it can do better than this.
        let later = format!("the {name}");
        prop_assert!(fit(&name, &later) >= Some(Fit::Words));
        prop_assert!(Fit::Whole > Fit::Begins && Fit::Begins > Fit::Words && Fit::Words > Fit::Inside);
        prop_assert!(Fit::Inside > Fit::Close(1000));
    }
}

#[test]
fn the_same_name_written_differently_is_the_same() {
    for (a, b) in [
        ("Pokémon", "POKEMON"),
        ("Đêm trăng", "dem trang"),
        ("ＦＵＬＬ　ｗｉｄｅ", "full wide"),
        ("Straße", "STRASSE"),
        ("Jojo's", "JoJo’s"),
        ("きつね", "キツネ"),
        ("Οδυσσεύς", "ΟΔΥΣΣΕΎΣ"),
        ("مُحَمَّد", "محمد"),
        ("İstanbul", "istanbul"),
        ("  Night -- Garden!", "night garden"),
        ("น้ำ", "นำ"),
    ] {
        assert_eq!(fold(a), fold(b), "{a} and {b}");
    }
    assert_ne!(fold("की"), fold("क"), "Hindi vowels are letters, not accents");
    assert_eq!(fold("?!"), "");
}
#[test]
fn half_a_syllable_already_fits() {
    assert_eq!(fit(&fold("밤저"), &fold("밤정원")), Some(Fit::Begins));
    assert_eq!(fit(&fold("海"), &fold("夜の海の町")), Some(Fit::Inside));
    assert_eq!(fit("g", "night garden"), Some(Fit::Words));
    assert_eq!(fit("h", "night garden"), None);
    assert_eq!(fit("garden night", "night garden"), Some(Fit::Words));
    assert_eq!(fit("", "night"), None);
}
#[test]
fn a_slip_is_close_and_another_name_isnt() {
    for slip in ["nigt garden", "nihgt garden", "night gardn", "nught garden", "nightgarden"] {
        assert!(close(slip, "night garden").is_some(), "{slip}");
    }
    for slip in ["wya hmoe", "lnog", "homr wat"] {
        assert!(close(slip, "the long way home").is_some(), "{slip}");
    }
    assert_eq!(close("paper fox", "night garden"), None);
    assert_eq!(close("wya fox", "the long way home"), None);
}

#[test]
fn latin_letters_are_search_only_and_keep_voicing() {
    for (name, expected) in [
        ("さくら", "sakura"),
        ("キツネ", "kitsune"),
        ("ｶﾞｯｺｳ", "gakkou"),
        ("りゅう", "ryuu"),
        ("シャドウ", "shadou"),
        ("ドラゴン", "doragon"),
        ("小王子", "xiaowangzi"),
        ("달빛", "dalbit"),
        ("서울", "seoul"),
        ("한국", "hanguk"),
        ("Море", "more"),
        ("Δράκος", "drakos"),
        ("Ｃａｆé 星", "cafe xing"),
    ] {
        assert_eq!(latin(name).as_deref(), Some(expected), "{name}");
        assert_ne!(fold(name), expected);
    }
    assert_eq!(latin("Café"), None);
    assert_eq!(latin("🦊"), None);
    assert_eq!(latin("トラ"), latin("とら"));
    assert_ne!(latin("か"), latin("が"));
}

proptest! {
    #[test]
    fn latin_spellings_are_already_folded_and_can_be_found(name in name()) {
        if let Some(other) = latin(&name) {
            prop_assert!(!other.is_empty() && other.is_ascii());
            prop_assert_eq!(fold(&other), other.clone());
            prop_assert!(needed(&other).is_subset(&pieces(&other)));
        }
    }
}
