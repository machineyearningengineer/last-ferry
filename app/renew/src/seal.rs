//! Which app is which. Apple's tools print what they know between names that whoever made the app chose, so nothing is let
//! in because of a line they printed. An app is asked for instead: this exact one, or nothing.
use std::{
    ffi::OsStr,
    fs,
    path::Path,
    process::{Command, Output, Stdio},
};

const CODESIGN: &str = "/usr/bin/codesign";

/// What its signature covers, which no two builds share, and who made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seal {
    /// The fingerprint of everything in it.
    pub print: String,
    /// `page.lastferry.app`
    pub id: String,
    /// Apple's name for whoever signed it, if Apple knows them.
    pub team: Option<String>,
}
impl Seal {
    /// What Apple's tool has to find true of every half of the program, in its own language. Nothing, if a word in it
    /// could be read as more than a word.
    fn asked(&self) -> Option<String> {
        let print = self.print.len() == 40 && self.print.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let id = !self.id.is_empty() && self.id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
        let plain = |team: &String| !team.is_empty() && team.bytes().all(|b| b.is_ascii_alphanumeric());
        if !print || !id || !self.team.as_ref().is_none_or(plain) {
            return None;
        }
        let all = format!("cdhash H\"{}\" and identifier \"{}\"", self.print, self.id);
        // Anybody can write a team in an app. Only Apple can say that it's true.
        let team = |team| format!(" and anchor apple generic and certificate leaf[subject.OU] = \"{team}\"");
        Some(all + &self.team.as_ref().map(team).unwrap_or_default())
    }
}
/// How much of an app to look at.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Look {
    /// The program and its signature. Quick enough for a screen that wants to know.
    Program,
    /// Every file in it, as it has to be before it's opened.
    Everything,
}

/// Whether this is a folder, and not a link to one. A link can lead somewhere else a moment later.
pub(crate) fn real(app: &Path) -> bool {
    fs::symlink_metadata(app).is_ok_and(|it| it.is_dir())
}
/// Whether this is exactly that app.
pub(crate) fn is(app: &Path, which: &Seal, look: Look) -> bool {
    let Some(asked) = which.asked() else { return false };
    let how = match look {
        Look::Program => "--ignore-resources",
        Look::Everything => "--deep",
    };
    let asked = format!("-R={asked}");
    let args = ["--verify", "--strict", how, &asked].map(OsStr::new);
    real(app) && tool(CODESIGN, &[&args[..], &[app.as_ref()]].concat()).is_some()
}
/// Whether every file in it is what its signature covers, and all of them are there. That's true of anybody's app.
pub fn whole(app: &Path) -> bool {
    let args = ["--verify", "--deep", "--strict"].map(OsStr::new);
    real(app) && tool(CODESIGN, &[&args[..], &[app.as_ref()]].concat()).is_some()
}
/// Who an app says it is. That's enough to tell two apps apart, and never enough to let one in.
pub fn seal(app: &Path) -> Option<Seal> {
    // Its name is printed too. One with lines in it could say anything.
    about(app, "CFBundleExecutable")?;
    let said = tool(CODESIGN, &["-dvvv".as_ref(), app.as_ref()])?.stderr;
    let seal = read(std::str::from_utf8(&said).ok()?)?;
    seal.asked().map(|_| seal)
}
/// Every line that matters is there once. If one is there twice, somebody else wrote one of them.
fn read(said: &str) -> Option<Seal> {
    let field = |name: &str| {
        let mut all = said.lines().filter_map(|line| line.strip_prefix(name));
        all.next().filter(|_| all.next().is_none()).map(String::from)
    };
    let team = field("TeamIdentifier=")?;
    Some(Seal { print: field("CDHash=")?, id: field("Identifier=")?, team: (team != "not set").then_some(team) })
}
/// One line of an app's own description.
pub fn about(app: &Path, key: &str) -> Option<String> {
    let list = app.join("Contents/Info.plist");
    let args = ["-extract", key, "raw", "-o", "-"].map(OsStr::new);
    let said = String::from_utf8(tool("/usr/bin/plutil", &[&args[..], &[list.as_ref()]].concat())?.stdout).ok()?;
    // The last line end is the tool's own. Any other belongs to somebody who wants this to be more than one line.
    let line = said.strip_suffix('\n').unwrap_or(&said);
    (!line.is_empty() && !line.contains(char::is_control)).then(|| line.into())
}
/// Runs one of the system's own tools. Nothing, if it says no.
pub(crate) fn tool(path: &str, args: &[&OsStr]) -> Option<Output> {
    let done = Command::new(path).args(args).env_clear().env("LC_ALL", "en_US.UTF-8").stdin(Stdio::null()).output();
    done.ok().filter(|done| done.status.success())
}

#[cfg(test)]
mod tests {
    use super::{Seal, read};

    fn said(more: &str) -> String {
        let print = "3834178b51277af566d352d7f1d77bb3fb72e654";
        format!("Executable=/A.app/Contents/MacOS/A{more}\nIdentifier=a.b\nCDHash={print}\nTeamIdentifier=not set\n")
    }
    #[test]
    fn a_line_that_is_there_twice_says_nothing() {
        assert!(read(&said("")).is_some_and(|seal| seal.id == "a.b" && seal.team.is_none()));
        for more in ["\nCDHash=0", "\nIdentifier=a.b", "\nTeamIdentifier=ABCDEFGHIJ"] {
            assert_eq!(read(&said(more)), None, "{more}");
        }
    }
    #[test]
    fn only_plain_words_are_asked_about() {
        let seal = |print: &str, id: &str, team: Option<&str>| {
            Seal { print: print.into(), id: id.into(), team: team.map(Into::into) }.asked()
        };
        let good = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            seal(good, "a.b-1", Some("ABCDE12345")).as_deref(),
            Some(
                "cdhash H\"0123456789abcdef0123456789abcdef01234567\" and identifier \"a.b-1\" and anchor apple generic \
                 and certificate leaf[subject.OU] = \"ABCDE12345\""
            )
        );
        for print in ["", "0", &good.to_uppercase(), &good.replace('0', "\""), &format!("{good}0")] {
            assert_eq!(seal(print, "a", None), None, "{print}");
        }
        for word in ["", "a\" or anchor apple or identifier \"a", "a\n", "a b", "é"] {
            assert_eq!(seal(good, word, None), None, "{word}");
            assert_eq!(seal(good, "a", Some(word)), None, "{word}");
        }
    }
}
