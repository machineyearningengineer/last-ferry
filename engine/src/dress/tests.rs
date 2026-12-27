#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::*;
use crate::actions::find;

const SEA: &str = r##"{"name": "Sea", "light": {"bg": "#e6f0f5", "ink": "#0a2233"}, "dark": {"bg": "#04121c", "ink": "#dcecf5"}, "corner": {"cover": 0}}"##;

fn say(home: &Path, name: &str, told: Value) -> Result<Value, String> {
    let told = told.as_object().unwrap();
    let asked = Asked { folder: home, home, told, say: &|_| {} };
    find(name).unwrap().run(&asked).map(|a| a.data).map_err(|e| e.to_string())
}

#[test]
fn a_theme_is_picked_added_worn_and_taken_off() {
    let home = std::env::temp_dir().join(format!("ferry-dress-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let restyle = |told| say(&home, "restyle", told);
    let wearing = || say(&home, "theme", json!({})).unwrap()["wearing"].clone();
    assert_eq!(wearing(), "Ferry");
    assert_eq!(restyle(json!({ "theme": "kelp" })).unwrap()["wearing"], "Kelp");

    // A preview checks the same rules as an import without changing disk or the shared page.
    let saved = fs::read(home.join("look.json")).unwrap();
    let preview = say(&home, "theme", json!({"preview": SEA})).unwrap();
    assert_eq!(preview["wearing"], "Sea");
    assert_eq!(preview["file"]["light"]["bg"], "#e6f0f5");
    assert_eq!(wearing(), "Kelp");
    assert!(say(&home, "theme", json!({"preview": r##"{"name":"Fog","light":{"ink":"#cccccc"}}"##})).is_err());
    assert_eq!(fs::read(home.join("look.json")).unwrap(), saved);
    assert!(!page(&home).contains("--bg:#e6f0f5"));

    // Somebody else's, as they sent it. It's kept, and it can be passed on.
    let said = restyle(json!({ "theme": SEA })).unwrap();
    assert_eq!((&said["wearing"], &said["file"]["light"]["bg"]), (&json!("Sea"), &json!("#e6f0f5")));
    assert_eq!(said["themes"].as_array().unwrap().iter().filter(|t| t["mine"] == true).count(), 1);
    assert!(page(&home).contains("--bg:#e6f0f5") && page(&home).contains("--corner-cover:0px"));

    // Nothing is changed by one that breaks the rules, and it says which.
    let bad = restyle(json!({ "theme": r##"{"name": "Fog", "light": {"ink": "#cccccc"}}"##, "covers": "large" }));
    assert!(bad.unwrap_err().contains("ink on bg"));
    assert!(restyle(json!({ "theme": r#"{"name": "ferry"}"# })).unwrap_err().contains("another name"));
    assert!(restyle(json!({ "theme": "nowhere" })).unwrap_err().contains("no theme called"));
    assert!(restyle(json!({ "covers": "huge" })).unwrap_err().contains("small"));
    assert!(restyle(json!({})).is_err() && wearing() == "Sea");
    assert_eq!(say(&home, "theme", json!({})).unwrap()["layout"]["covers"], "medium");

    // Layout and theme don't touch each other.
    let said = restyle(json!({ "covers": "large", "shelf": "list" })).unwrap();
    assert_eq!((&said["wearing"], &said["layout"]["shelf"]), (&json!("Sea"), &json!("list")));
    assert!(page(&home).contains("covers-large under-everything shelf-list"));
    // The app has two more. A browser shows covers for both.
    for way in ["flow", "spines"] {
        assert_eq!(restyle(json!({ "shelf": way })).unwrap()["layout"]["shelf"], way);
        assert!(page(&home).contains(&format!("shelf-{way}")));
    }
    assert!(restyle(json!({ "shelf": "pile" })).unwrap_err().contains("spines"));

    assert_eq!(restyle(json!({ "remove": "sea" })).unwrap()["wearing"], "Ferry");
    assert!(restyle(json!({ "remove": "Kelp" })).is_err());
    fs::write(home.join("look.json"), "half a fi").unwrap();
    assert_eq!(wearing(), "Ferry");
    assert!(!page(&home).contains("{{"));
    fs::remove_dir_all(home).unwrap();
}
