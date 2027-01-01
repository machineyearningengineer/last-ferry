//! The rules, and what to do when one is broken. A rule that isn't here isn't a rule.
use crate::{Any, grid, keeps, sheets, strays};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

/// The core stays small enough to read in one sitting.
const CORE_LINES: usize = 1950;
/// Any other Rust file.
const FILE_LINES: usize = 350;
/// What agents have to read before they start.
const AGENTS_LINES: usize = 30;
/// Each one is something we have to trust. Adding to this list is a decision, so it goes in docs/decisions.md.
const CORE_TRUSTS: [&str; 7] = ["crc32fast", "ed25519-dalek", "miniz_oxide", "ml-dsa", "serde", "serde_json", "sha2"];
/// What GitHub has to run on every change. A check nobody runs isn't a check.
const RUN_EVERYWHERE: [&str; 12] = [
    "cargo gate",
    "cargo clippy",
    "cargo kani",
    "wasm32v1-none",
    "npm test",
    "npm run ferry:rust",
    "npm run ferry:program",
    "ferry/linux.sh",
    "research/proofs/check.sh",
    "research/proofs/trace/check.sh",
    "typst compile",
    "prototype/mldsa/make.sh check",
];

/// Only exclude the annotated item. A test module can sit above production code.
fn production(text: &str) -> Any<usize> {
    use syn::spanned::Spanned;
    let mut lines = text.lines().count();
    if !text.contains("#[cfg(") {
        return Ok(lines);
    }
    for item in syn::parse_file(text)?.items {
        let attrs = match &item {
            syn::Item::Mod(m) => &m.attrs,
            syn::Item::Impl(i) => &i.attrs,
            syn::Item::Fn(f) => &f.attrs,
            _ => continue,
        };
        if attrs.iter().any(|a| {
            a.path().is_ident("cfg") && a.parse_args::<syn::Ident>().is_ok_and(|id| id == "test" || id == "kani")
        }) {
            let span = item.span();
            let range = span.byte_range();
            let before = text[..range.start].rsplit('\n').next().unwrap_or_default();
            let after = text[range.end..].split('\n').next().unwrap_or_default();
            if before.trim().is_empty() && after.trim().is_empty() {
                lines -= span.end().line - span.start().line + 1;
            }
        }
    }
    Ok(lines)
}

pub(crate) fn broken(root: &Path) -> Any<Vec<String>> {
    let files = tracked(root)?;
    let read = |path: &str| fs::read_to_string(root.join(path));
    let mut wrong = map(&read("README.md")?, &files);

    let mut core = 0;
    for path in files.iter().filter(|p| p.ends_with(".rs") && !p.starts_with("research/")) {
        let text = read(path)?;
        let lines = production(&text).map_err(|e| format!("{path}: {e}"))?;
        if path.starts_with("core/src/") {
            core += lines;
        }
        if lines > FILE_LINES {
            wrong.push(format!("{path} has {lines} lines. Split it by meaning. The most is {FILE_LINES}"));
        }
        if text.contains("rusqlite") && !path.starts_with("engine/src/shelf") && !path.starts_with("gate/") {
            wrong.push(format!("{path} talks to the database. Only engine/src/shelf does that. Add a method there"));
        }
    }
    if core > CORE_LINES {
        wrong.push(format!("The core has {core} lines and the most is {CORE_LINES}. Does this belong in a program?"));
    }
    wrong.extend(trusts(&read("core/Cargo.toml")?));

    let agents = read("AGENTS.md")?.lines().count();
    if agents > AGENTS_LINES {
        wrong.push(format!("AGENTS.md has {agents} lines and the most is {AGENTS_LINES}. Turn a line into a check"));
    }
    let github = read(".github/workflows/test.yml")?;
    for path in files.iter().filter(|p| p.starts_with(".github/workflows/")) {
        wrong.extend(loose(path, &read(path)?));
    }
    let missing = RUN_EVERYWHERE.iter().filter(|c| !github.contains(**c));
    wrong.extend(missing.map(|c| format!("GitHub doesn't run `{c}`. Add it to .github/workflows/test.yml")));

    wrong.extend(performance(&github, &read("package.json")?)?);

    let mut screens = vec![];
    let never = strays::never(&read("docs/words.md")?);
    for path in files.iter().filter(|p| p.starts_with("app/") && p.ends_with(".contract") && !p.contains(".test.")) {
        wrong.extend(strays::strays(path, &read(path)?, &never));
        screens.push((path.clone(), read(path)?));
    }
    wrong.extend(sheets::astray(&screens));
    wrong.extend(sheets::hop(&read("site/hop.js")?, &read("app/modules/ferry/apple/Boat.swift")?));

    for path in files.iter().filter(|p| p.starts_with("app/modules/") && p.ends_with(".swift")) {
        let text = read(path)?;
        wrong.extend(strays::native(path, &text));
        wrong.extend(keeps::kept(path, &text));
    }
    wrong.extend(keeps::unused(|path| read(path).ok()));

    let kinds = [".css", ".js", ".mjs"];
    for path in files.iter().filter(|p| p.starts_with("site/") && kinds.iter().any(|k| p.ends_with(k))) {
        wrong.extend(strays::site(path, &read(path)?));
    }

    wrong.extend(unproved(&read("paper/claims.json")?, |path| read(path).ok())?);

    wrong.extend(grid::holes(&read("spec/grid.json")?, |path| read(path).ok())?);

    let today = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() / 86_400;
    for path in files.iter().filter(|p| p.ends_with(".md")) {
        let text = read(path)?;
        wrong.extend(dead_links(root, path, &text));
        wrong.extend(expired(path, &text, today));
    }
    Ok(wrong)
}

/// A comment or a different npm command must not stand in for running the work limits.
fn performance(workflow: &str, package: &str) -> Any<Vec<String>> {
    let mut wrong = vec![];
    let package: Value = serde_json::from_str(package)?;
    if package["scripts"]["performance"] != "node ferry/performance.mjs" {
        wrong.push("Restore npm run performance in package.json to run node ferry/performance.mjs".into());
    }
    if !workflow.lines().any(|line| line.trim() == "- run: npm run performance") {
        wrong.push("Run npm run performance in .github/workflows/test.yml".into());
    }
    Ok(wrong)
}

fn tracked(root: &Path) -> Any<Vec<String>> {
    let git = Command::new("git").args(["ls-files", "-co", "--exclude-standard"]).current_dir(root).output()?;
    let all = String::from_utf8(git.stdout)?;
    Ok(all.lines().filter(|p| root.join(p).exists()).map(str::to_string).collect())
}

/// Every claim in the paper names a proof, and the proof is really there.
fn unproved(claims: &str, read: impl Fn(&str) -> Option<String>) -> Any<Vec<String>> {
    let claims: Vec<Value> = serde_json::from_str(claims)?;
    let text = |v: &Value, field: &str| v[field].as_str().unwrap_or_default().to_string();
    let mut wrong = vec![];
    for claim in &claims {
        let proofs = claim["proofs"].as_array().map_or(&[][..], Vec::as_slice);
        if proofs.is_empty() {
            wrong.push(format!("The paper claims “{}” and nothing proves it", text(claim, "claim")));
        }
        for proof in proofs {
            let (file, name) = (text(proof, "file"), text(proof, "name"));
            if name.is_empty() || !read(&file).is_some_and(|all| all.contains(&name)) {
                wrong.push(format!(
                    "The paper says “{name}” in {file} proves “{}”. It isn't there",
                    text(claim, "claim")
                ));
            }
        }
    }
    Ok(wrong)
}

/// The map in the README names every folder, and only folders that exist.
fn map(readme: &str, files: &[String]) -> Vec<String> {
    let real: BTreeSet<&str> =
        files.iter().filter_map(|p| p.split_once('/')).map(|(dir, _)| dir).filter(|d| !d.starts_with('.')).collect();
    let drawn: BTreeSet<&str> =
        readme.lines().filter_map(|l| l.strip_prefix("| [`")?.split_once("/`]")).map(|x| x.0).collect();
    let lost = real.difference(&drawn).map(|d| format!("{d}/ isn't on the map in README.md. Say what it's for"));
    lost.chain(drawn.difference(&real).map(|d| format!("README.md's map shows {d}/, which is gone"))).collect()
}

fn trusts(manifest: &str) -> Vec<String> {
    let own = manifest.split("[dependencies]").nth(1).and_then(|s| s.split("\n[").next()).unwrap_or("");
    let names = own.lines().filter_map(|l| l.split_once('=')).map(|(name, _)| name.trim());
    names
        .filter(|name| !CORE_TRUSTS.contains(name))
        .map(|name| format!("core trusts something new: {name}. Do without it, or argue for it in docs/decisions.md"))
        .collect()
}

/// Other people's steps run with our keys, so each is named by its exact commit. A tag can be moved to something else.
fn loose(path: &str, text: &str) -> Vec<String> {
    let uses = text.lines().filter_map(|l| l.split_once("uses: ")).map(|(_, step)| step.trim());
    let exact = |s: &str| {
        s.split_once('@').and_then(|(_, at)| at.get(..40)).is_some_and(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    uses.filter(|s| !exact(s)).map(|s| format!("{path} uses {s}. Name the exact commit, then `# v1.2.3`")).collect()
}

fn dead_links(root: &Path, path: &str, text: &str) -> Vec<String> {
    let here = root.join(path).parent().map(PathBuf::from).unwrap_or_default();
    let links = text.split("](").skip(1).filter_map(|rest| rest.split_once(')')).map(|(link, _)| link);
    links
        .filter(|l| !l.contains("://") && !l.starts_with(['#', '/']) && !l.contains(char::is_whitespace))
        .filter_map(|l| l.split('#').next())
        .filter(|l| !here.join(l).exists() && !l.ends_with(".html"))
        .map(|l| format!("{path} links to {l}, which doesn't exist"))
        .collect()
}

/// A workaround says when to look at it again: `Until 2027-03-01: …`. After that day it has to be removed or renewed.
fn expired(path: &str, text: &str, today: u64) -> Vec<String> {
    let dates = text.lines().filter_map(|l| l.split_once("Until ")?.1.get(..11)?.strip_suffix(':'));
    dates
        .filter(|date| days(date).is_some_and(|d| d < today))
        .map(|date| format!("{path} has a workaround that ran out on {date}. Try without it"))
        .collect()
}
/// Days since 1970, by Howard Hinnant's method.
fn days(date: &str) -> Option<u64> {
    let [y, m, d] = *date.splitn(3, '-').map(|n| n.parse::<u64>().ok()).collect::<Option<Vec<_>>>()?.as_slice() else {
        return None;
    };
    let (y, m) = if m > 2 { (y, m - 3) } else { (y.checked_sub(1)?, m + 9) };
    (y * 365 + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d).checked_sub(719_469)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_after_tests_and_proofs_counts() {
        let source = "fn first() {}\n#[cfg(test)]\nmod tests;\n#[cfg(kani)]\nimpl A {\n}\nfn last() {}";
        assert_eq!(production(source).unwrap(), 2);
        assert_eq!(production("#[cfg(test)] mod tests; fn live() {}").unwrap(), 1);
        assert_eq!(production("#[cfg(not(test))]\nfn live() {}").unwrap(), 2);
    }

    #[test]
    fn each_rule_notices_when_it_is_broken() {
        let package = r#"{"scripts":{"performance":"node ferry/performance.mjs"}}"#;
        assert!(performance("      - run: npm run performance", package).unwrap().is_empty());
        assert_eq!(performance("# - run: npm run performance", "{}").unwrap().len(), 2);
        let files = ["core/a.rs".to_string(), ".github/x".into()];
        assert!(map("| [`core/`](core) | x |", &files).is_empty());
        assert_eq!(map("| [`gone/`](gone) | x |", &files).len(), 2);
        assert!(trusts("[dependencies]\nserde = 1\n\n[dev-dependencies]\nproptest = 1").is_empty());
        assert_eq!(trusts("[dependencies]\ntokio = 1").len(), 1);
        assert_eq!(dead_links(Path::new("/"), "a.md", "[x](nowhere.md) [y](https://a.b)").len(), 1);
        assert_eq!(loose("a.yml", "- uses: actions/checkout@v7").len(), 1);
        assert!(loose("a.yml", &format!("- uses: a/b@{} # v7", "0a".repeat(20))).is_empty());
        let claim = |name: &str| format!(r#"[{{"claim": "x", "proofs": [{{"file": "a", "name": "{name}"}}]}}]"#);
        let file = |_: &str| Some("fn it_holds()".to_string());
        assert!(unproved(&claim("it_holds"), file).unwrap().is_empty());
        assert_eq!(unproved(&claim("it_fell_over"), file).unwrap().len(), 1);
        assert_eq!(unproved(r#"[{"claim": "x", "proofs": []}]"#, file).unwrap().len(), 1);
        assert_eq!(days("1970-01-01"), Some(0));
        assert_eq!(days("2026-12-22"), Some(20_809));
        assert_eq!(expired("a.md", "Until 2026-12-01: split long jobs", 20_809).len(), 1);
        assert!(expired("a.md", "Until 2027-01-01: split long jobs", 20_809).is_empty());
    }
}
