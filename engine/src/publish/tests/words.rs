//! Everything that's signed is shown first.
use super::Desk;
use serde_json::{Value, json};

#[test]
fn every_word_thats_signed_is_in_the_review() {
    let desk = Desk::new("words").named();
    let info = |summary: &str| {
        format!(
            "<Title>The Lamp</Title><Number>7</Number><Year>2019</Year><Translator>Bo Park</Translator>\
             <Genre>Sea</Genre><LocalizedSeries>Maré Baixa</LocalizedSeries><Manga>YesAndRightToLeft</Manga><Summary>{summary}</Summary>"
        )
    };
    desk.0.put_with("Low Tide/1.cbz", 1, Some(&info("Only for the editor")));
    desk.0.put("Low Tide/2.cbz", 2);
    let told = json!({ "series": desk.0.series()["Low Tide"], "to": desk.out(), "lang": "pt" });
    let seen = desk.0.answer("publish", told.clone()).unwrap();
    // Whatever goes into the folder about itself is what was shown, field by field.
    desk.publish_as("Low Tide", json!({ "lang": "pt" })).unwrap();
    let mut some = 0;
    for file in desk.files() {
        let raw = std::fs::read(desk.out().join("f").join(file)).unwrap();
        let Ok(sealed) = serde_json::from_slice::<Value>(&raw) else { continue };
        let signed: Value = serde_json::from_str(sealed["body"].as_str().unwrap()).unwrap();
        let inside = signed.get("about").filter(|about| about.is_object());
        for (field, said) in inside.and_then(Value::as_object).into_iter().flatten() {
            let said = said.as_array().cloned().unwrap_or_else(|| vec![said.clone()]);
            for one in said {
                some += 1;
                let text = one.as_str().map_or(one.to_string(), String::from);
                let shown = |one: &Value| one["field"] == *field && one["said"].to_string().contains(&text);
                let all = seen.data["said"].as_array().unwrap();
                let title = seen.data["chapters"].to_string().contains(&text);
                assert!(all.iter().any(shown) || title || text == "rtl", "{field}: {text} in {}", seen.data["said"]);
            }
        }
    }
    assert!(some > 4, "{some}");
    for word in ["Only for the editor", "The Lamp", "2019"] {
        assert!(seen.text.contains(word), "{word} in {}", seen.text);
    }
    // And it's what you said yes to.
    desk.0.put_with("Low Tide/1.cbz", 1, Some(&info("Something else")));
    let mut told = told;
    told["check"] = desk.look("Low Tide")["check"].clone();
    desk.0.put_with("Low Tide/1.cbz", 1, Some(&info("Another thing")));
    desk.0.series();
    assert!(desk.0.ask("publish", told).unwrap_err().to_string().contains("Something changed"));
}

#[test]
fn a_link_is_listed_once() {
    let desk = Desk::new("words-links").named();
    let (one, two) = ("https://example.org/ann", "https://example.org/shop");
    let told = desk.0.ask("profile", json!({ "links": format!("{one} {two} {one} {one} {one} {one}") })).unwrap();
    assert_eq!(told["links"], json!([one, two]));
    assert_eq!(super::shown(None, &[one, one, two].map(String::from)).1, [one, two]);
}
