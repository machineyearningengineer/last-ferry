//! Decides what a commit may be shipped as. `ship.yml` does what this says and decides nothing itself.
//!
//! Edge is the newest commit that passed every test. A release is an edge build that people have already used.
use crate::Any;
use std::{env, path::Path, process::Command};

#[derive(Debug, PartialEq)]
enum Ship {
    Edge { version: String, tag: String },
    Release { version: String, tag: String },
    Nothing(&'static str),
}

struct Facts<'a> {
    /// The version in Cargo.toml: the next release, never the last one.
    next: &'a str,
    /// The tag somebody pushed, if that's what started this.
    pushed: Option<&'a str>,
    tested: bool,
    commit: &'a str,
    /// When the commit was made, and not the build, so building it again gives the same version.
    when: &'a str,
    /// Tags on this commit, and every tag there is.
    here: &'a [&'a str],
    all: &'a [&'a str],
}

fn decide(f: &Facts) -> Result<Ship, String> {
    let (released, edge) = (format!("v{}", f.next), format!("v{}-edge.", f.next));
    let had_edge = f.here.iter().any(|t| t.starts_with(&edge));
    if !f.tested {
        return Err("Test hasn't passed on this commit. Wait for it, or fix it".into());
    }
    if let Some(tag) = f.pushed {
        return if tag != released {
            Err(format!("The tag is {tag}, but Cargo.toml says {}. They have to match", f.next))
        } else if !had_edge {
            Err("This commit was never an edge build. Run Ship by hand on it, use that build, then tag it".into())
        } else {
            Ok(Ship::Release { version: f.next.into(), tag: released })
        };
    }
    if had_edge {
        return Ok(Ship::Nothing("This commit is already the edge build"));
    }
    if f.all.contains(&released.as_str()) {
        return Err(format!("{} is already released. Raise the version in Cargo.toml", f.next));
    }
    let short = f.commit.get(..7).ok_or("that isn't a commit")?;
    let version = format!("{}-edge.{}.g{short}", f.next, f.when);
    Ok(Ship::Edge { tag: format!("v{version}"), version })
}

fn ask(root: &Path, program: &str, args: &[&str]) -> Any<String> {
    let said = Command::new(program).args(args).current_dir(root).output()?;
    if !said.status.success() {
        return Err(format!("{program} {}: {}", args.join(" "), String::from_utf8_lossy(&said.stderr)).into());
    }
    Ok(String::from_utf8(said.stdout)?.trim().to_string())
}

/// Prints `channel`, `version` and `tag`, one to a line, the way GitHub reads them.
pub(crate) fn ship(root: &Path) -> Any<String> {
    let commit = ask(root, "git", &["rev-parse", "HEAD"])?;
    // To the minute, so two builds from one day are in order wherever they're listed.
    let when = ["TZ=UTC", "git", "show", "-s", "--format=%cd", "--date=format-local:%Y%m%d%H%M", "HEAD"];
    let when = ask(root, "env", &when)?;
    let (here, all) = (ask(root, "git", &["tag", "--points-at", "HEAD"])?, ask(root, "git", &["tag"])?);
    let runs = ["run", "list", "--workflow", "test.yml", "--commit", &commit, "--json", "conclusion", "--jq"];
    let tested = ask(root, "gh", &[&runs[..], &["any(.conclusion == \"success\")"]].concat())? == "true";
    let name = env::var("GITHUB_REF_NAME").unwrap_or_default();
    let pushed = (env::var("GITHUB_REF_TYPE").as_deref() == Ok("tag")).then_some(name.as_str());
    let (here, all): (Vec<_>, Vec<_>) = (here.lines().collect(), all.lines().collect());
    let next = env!("CARGO_PKG_VERSION");
    let facts = Facts { next, pushed, tested, commit: &commit, when: &when, here: &here, all: &all };
    Ok(match decide(&facts)? {
        Ship::Edge { version, tag } => format!("channel=edge\nversion={version}\ntag={tag}"),
        Ship::Release { version, tag } => format!("channel=release\nversion={version}\ntag={tag}"),
        Ship::Nothing(why) => {
            eprintln!("{why}");
            "channel=nothing".into()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGE: &str = "v0.2.0-edge.202612221405.g4730700";
    const FACTS: Facts = Facts {
        next: "0.2.0",
        pushed: None,
        tested: true,
        commit: "4730700abc",
        when: "202612221405",
        here: &[],
        all: &["v0.1.0"],
    };

    #[test]
    fn a_new_tested_commit_goes_to_edge() {
        let version = EDGE.trim_start_matches('v').to_string();
        assert_eq!(decide(&FACTS), Ok(Ship::Edge { version, tag: EDGE.into() }));
    }
    #[test]
    fn nothing_ships_untested() {
        assert!(decide(&Facts { tested: false, ..FACTS }).is_err());
        assert!(decide(&Facts { tested: false, pushed: Some("v0.2.0"), here: &[EDGE], ..FACTS }).is_err());
    }
    #[test]
    fn the_same_commit_is_never_built_twice() {
        assert!(matches!(decide(&Facts { here: &[EDGE], ..FACTS }), Ok(Ship::Nothing(_))));
    }
    #[test]
    fn a_release_was_an_edge_build_first() {
        let tagged = Facts { pushed: Some("v0.2.0"), all: &["v0.2.0"], ..FACTS };
        assert!(decide(&tagged).is_err());
        let used = Facts { here: &[EDGE, "v0.2.0"], ..tagged };
        assert_eq!(decide(&used), Ok(Ship::Release { version: "0.2.0".into(), tag: "v0.2.0".into() }));
    }
    #[test]
    fn a_tag_has_to_match_the_version() {
        assert!(decide(&Facts { pushed: Some("v0.3.0"), here: &[EDGE], ..FACTS }).is_err());
    }
    #[test]
    fn edge_never_sorts_below_the_last_release() {
        assert!(decide(&Facts { all: &["v0.2.0"], ..FACTS }).is_err());
    }
}
