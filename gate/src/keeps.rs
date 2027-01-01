//! The app draws and asks. What's remembered belongs to the engine, so every app and the terminal get the same answer.

/// Swift that may write a file, on how many lines, and what for. None of these holds anything you did in Ferry. Changing a
/// number is a decision.
const WRITES: [(&str, usize, &str); 7] = [
    ("app/modules/ferry/apple/ArchiveComic.swift", 3, "unpacks a comic you chose into your comics folder"),
    ("app/modules/ferry/apple/PDFComic.swift", 2, "draws a PDF you chose into your comics folder"),
    ("app/modules/ferry/apple/FeedbackFile.swift", 2, "saves a report where you asked"),
    ("app/modules/ferry/apple/Ferry.swift", 1, "hands another app a copy to open"),
    ("app/modules/ferry/apple/KeptFolder.swift", 3, "keeps the system's permission to open a folder"),
    ("app/modules/ferry/ios/Device.swift", 1, "moves a file you shared into your comics folder"),
    ("app/modules/ferry/macos/Device.swift", 3, "keeps a folder's permission, and saves copies where you asked"),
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

fn writes(text: &str) -> usize {
    let code = text.lines().filter(|l| !l.trim_start().starts_with("//"));
    code.filter(|l| MARKS.iter().any(|m| l.contains(m))).count()
}
/// Swift that starts keeping something of its own, or a reason that's no longer needed. `read` is nothing for a file that's gone.
pub(crate) fn kept<'a>(swift: impl Iterator<Item = &'a str>, read: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let listed = |path: &str| WRITES.iter().any(|(may, ..)| *may == path);
    let new = swift.filter(|path| !listed(path)).map(|path| (path, 0, "nothing"));
    new.chain(WRITES)
        .filter_map(|(path, may, why)| {
            let found = read(path).map_or(0, |text| writes(&text));
            (found != may).then(|| {
                format!(
                    "{path} writes files on {found} lines, and gate/src/keeps.rs allows {may} ({why}). \
                     If it's something to remember, keep it in engine/ and ask through the door. If not, change the number and say why"
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_cannot_start_keeping_things() {
        let right = |path: &str| {
            let n = WRITES.iter().find(|(may, ..)| *may == path)?.1;
            Some("try data.write(to: file)\n".repeat(n))
        };
        assert!(kept([].into_iter(), right).is_empty());
        let new = "app/modules/ferry/apple/Places.swift";
        for bad in
            ["try data.write(to: file)", "UserDefaults.standard.set(page, forKey: id)", "sqlite3_open(path, &db)"]
        {
            assert_eq!(kept([new].into_iter(), |p| right(p).or(Some(bad.into()))).len(), 1, "{bad}");
        }
        for good in ["// data.write(to: file)", "try Data(contentsOf: file)", "try files.removeItem(at: slot)"] {
            assert!(kept([new].into_iter(), |p| right(p).or(Some(good.into()))).is_empty(), "{good}");
        }
        // One more write in a file that already has a reason, and a reason for a file that's gone.
        let more = |path: &str| right(path).map(|t| t + "UserDefaults.standard");
        assert_eq!(kept([].into_iter(), more).len(), WRITES.len());
        assert_eq!(kept([].into_iter(), |_| None).len(), WRITES.len());
    }
}
