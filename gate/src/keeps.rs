//! The app draws and asks. What's remembered belongs to the engine, so every app and the terminal get the same answer.

/// Swift that may write a file, and what for. None of these holds anything you did in Ferry. Adding one is a decision.
const WRITES: [(&str, &str); 7] = [
    ("app/modules/ferry/apple/ArchiveComic.swift", "unpacks a comic you chose into your comics folder"),
    ("app/modules/ferry/apple/PDFComic.swift", "draws a PDF you chose into your comics folder"),
    ("app/modules/ferry/apple/FeedbackFile.swift", "saves a report where you asked"),
    ("app/modules/ferry/apple/Ferry.swift", "hands another app a copy to open"),
    ("app/modules/ferry/apple/KeptFolder.swift", "keeps the system's permission to open a folder"),
    ("app/modules/ferry/ios/Device.swift", "moves a file you shared into your comics folder"),
    ("app/modules/ferry/macos/Device.swift", "keeps a folder's permission, and saves copies where you asked"),
];
const MARKS: [&str; 8] = [
    ".write(to",
    "createFile(",
    ".moveItem(",
    ".copyItem(",
    "replaceItem",
    "(forWriting",
    "UserDefaults",
    "sqlite3_open",
];

/// A Swift file that starts keeping something of its own.
pub(crate) fn kept(path: &str, text: &str) -> Vec<String> {
    if WRITES.iter().any(|(may, _)| *may == path) {
        return vec![];
    }
    let code = text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//"));
    code.filter(|(_, l)| MARKS.iter().any(|m| l.contains(m)))
        .map(|(n, _)| {
            format!("{path}:{} keeps something in the app. Keep it in engine/ and ask through the door, or add a reason to gate/src/keeps.rs", n + 1)
        })
        .collect()
}

/// A permission for a file that's gone or no longer writes would let the next one through unread.
pub(crate) fn unused(read: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let writes = |path: &str| read(path).is_some_and(|text| MARKS.iter().any(|m| text.contains(m)));
    let idle = WRITES.iter().filter(|(path, _)| !writes(path));
    idle.map(|(path, why)| format!("gate/src/keeps.rs lets {path} write (“{why}”), and it doesn't. Take it out"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_cannot_start_keeping_things() {
        let new = "app/modules/ferry/apple/Places.swift";
        for bad in
            ["try data.write(to: file)", "UserDefaults.standard.set(page, forKey: id)", "sqlite3_open(path, &db)"]
        {
            assert_eq!(kept(new, bad).len(), 1, "{bad}");
            assert!(kept(WRITES[0].0, bad).is_empty());
        }
        for good in [
            "// data.write(to: file)",
            "let data = try Data(contentsOf: file)",
            "ferry_ask(door, asked)",
            "try files.removeItem(at: slot)",
        ] {
            assert!(kept(new, good).is_empty(), "{good}");
        }
        assert_eq!(unused(|_| None).len(), WRITES.len());
        assert!(unused(|_| Some("data.write(to: file)".into())).is_empty());
    }
}
