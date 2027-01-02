//! `cargo gate` says whether the repository keeps its own rules, and how to fix it if not.
//! `cargo gate make` writes every generated file again.
//! `cargo gate ship` says whether this commit can go to edge or be a release.
mod cases;
mod format;
mod grid;
mod layers;
mod look;
mod rules;
mod sheets;
mod ship;
mod strays;

use std::{
    env,
    error::Error,
    fs,
    path::Path,
    process::{self, Command, ExitCode},
};

type Any<T> = Result<T, Box<dyn Error>>;

fn title(words: &str) -> String {
    let mut all = words.chars();
    all.next().map_or_else(String::new, |first| first.to_uppercase().chain(all).collect())
}

/// A check reports differences in generated files. `cargo gate make` writes them again.
fn made(root: &Path) -> Any<Vec<(&'static str, String)>> {
    let format = fs::read_to_string(root.join("spec/format.json"))?;
    let look = fs::read_to_string(root.join("brand/look.json"))?;
    let read = |path: &str| fs::read_to_string(root.join(path));
    let parts = [read("app/look/parts.contract")?, read("app/look/choice.contract")?];
    Ok(vec![
        ("DESIGN.md", look::design(&look, &parts, &read("DESIGN.md")?)?),
        ("core/src/format.rs", format::rust(&format, format::Part::Core)?),
        ("core/discussion/src/format.rs", format::rust(&format, format::Part::Discussion)?),
        ("core/renewal/src/format.rs", format::rust(&format, format::Part::Renewal)?),
        ("spec/cases.json", cases::all()?),
        ("docs/grid.md", grid::page(&read("spec/grid.json")?)?),
        ("site/look.css", look::css(&look)?),
        ("site/look/themes.json", look::themes(&look)?),
        ("app/app.forma", look::forma(&look)?),
        ("app/look/style.contract", look::styles(&look)?),
        ("app/look/drawings.contract", look::drawings(&look, read)?),
        ("app/modules/ferry/apple/Ours.swift", look::native(&look)?),
    ])
}

/// The paper is made from the format and from measured numbers, so it goes out of date when they change. Only the Typst
/// that GitHub uses makes the same bytes. Without it this says nothing, and GitHub still checks.
fn paper(root: &Path) -> Any<Option<Vec<u8>>> {
    let ours = fs::read_to_string(root.join(".github/workflows/test.yml"))?;
    let wanted = ours.split_once("TYPST_VERSION: ").and_then(|(_, rest)| rest.split([',', ' ']).next()).unwrap_or("");
    let here = Command::new("typst").arg("--version").output();
    if !here.is_ok_and(|v| String::from_utf8_lossy(&v.stdout).split(' ').nth(1).map(str::trim) == Some(wanted)) {
        return Ok(None);
    }
    let pdf = env::temp_dir().join(format!("ferry-paper-{}.pdf", process::id()));
    let args = ["compile", "--root", ".", "--ignore-system-fonts", "--creation-timestamp", "0", "paper/last-ferry.typ"];
    let done = Command::new("typst").args(args).arg(&pdf).current_dir(root).output()?;
    if !done.status.success() {
        return Err(String::from_utf8_lossy(&done.stderr).into());
    }
    let made = fs::read(&pdf)?;
    fs::remove_file(&pdf)?;
    Ok(Some(made))
}

fn run() -> Any<Vec<String>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().ok_or("no repository")?;
    let make = match env::args().nth(1).as_deref() {
        None => false,
        Some("make") => true,
        Some("ship") => {
            println!("{}", ship::ship(root)?);
            return Ok(vec![]);
        }
        Some(other) => {
            return Err(
                format!("I don't know “{other}”. Use `cargo gate`, `cargo gate make` or `cargo gate ship`").into()
            );
        }
    };
    let mut wrong = vec![];
    let made = made(root)?.into_iter().map(|(path, text)| (path, text.into_bytes()));
    for (path, bytes) in made.chain(paper(root)?.map(|pdf| ("paper/last-ferry.pdf", pdf))) {
        if make {
            fs::write(root.join(path), bytes)?;
            println!("made {path}");
        } else if fs::read(root.join(path)).ok().as_deref() != Some(&bytes) {
            wrong.push(format!("{path} is out of date, or was edited by hand. Run `cargo gate make`"));
        }
    }
    wrong.extend(rules::broken(root)?);
    Ok(wrong)
}

fn main() -> ExitCode {
    match run() {
        Ok(wrong) if wrong.is_empty() => {
            eprintln!("Every rule is kept");
            ExitCode::SUCCESS
        }
        Ok(wrong) => {
            wrong.iter().for_each(|w| println!("✗ {w}"));
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("The gate itself failed: {e}");
            ExitCode::from(2)
        }
    }
}
