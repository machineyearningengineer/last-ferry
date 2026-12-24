//! `cargo gate` says whether the repository keeps its own rules, and how to fix it if not.
//! `cargo gate make` writes every generated file again.
//! `cargo gate ship` says whether this commit can go to edge or be a release.
mod cases;
mod format;
mod grid;
mod look;
mod rules;
mod ship;

use std::{env, error::Error, fs, path::Path, process::ExitCode};

type Any<T> = Result<T, Box<dyn Error>>;

/// Files made from something else. Editing one by hand does nothing, because the next check puts it back.
fn made(root: &Path) -> Any<Vec<(&'static str, String)>> {
    let format = fs::read_to_string(root.join("spec/format.json"))?;
    let look = fs::read_to_string(root.join("brand/look.json"))?;
    let read = |path: &str| fs::read_to_string(root.join(path));
    let parts = [read("app/look/parts.contract")?, read("app/look/choice.contract")?];
    Ok(vec![
        ("DESIGN.md", look::design(&look, &parts, &read("DESIGN.md")?)?),
        ("core/src/format.rs", format::rust(&format)?),
        ("spec/cases.json", cases::all()?),
        ("docs/grid.md", grid::page(&read("spec/grid.json")?)?),
        ("site/look.css", look::css(&look)?),
        ("site/look/themes.json", look::themes(&look)?),
        ("app/app.forma", look::forma(&look)?),
        ("app/look/style.contract", look::styles(&look)?),
    ])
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
    for (path, text) in made(root)? {
        if make {
            fs::write(root.join(path), text)?;
            println!("made {path}");
        } else if fs::read_to_string(root.join(path)).ok().as_deref() != Some(&text) {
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
