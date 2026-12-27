//! Exercise saved lists in disposable homes. Unreadable paths include directories,
//! so these tests also work when the process can read mode-000 files.
use crate::{R, copy::link, invite, keeping, known, servers::Server};
use ferry_core::{Print, SecretKey, format::Latest};
use std::{
    fs,
    path::{Path, PathBuf},
};

struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn home() -> R<Home> {
    let dir = std::env::temp_dir().join(format!("ferry-lists-{}", getrandom::u64()?));
    fs::create_dir(&dir)?;
    Ok(Home(dir))
}
fn damaged(name: &str, change: impl Fn(&Path) -> R<()>) -> R<()> {
    let tmp = home()?;
    let path = tmp.0.join(name);
    for bytes in ["[", "[{}]", r#"[{"secret":"never-print-this"}]"#] {
        fs::write(&path, bytes)?;
        let result = change(&tmp.0);
        assert_eq!(fs::read(&path)?, bytes.as_bytes());
        let error = result.expect_err("a damaged list must stop the change").to_string();
        assert!(error.contains(name) && !error.contains("never-print-this"), "{error}");
    }
    fs::remove_file(&path)?;
    fs::create_dir(&path)?;
    let error = change(&tmp.0).unwrap_err().to_string();
    assert!(error.contains(name) && path.is_dir(), "{error}");
    Ok(())
}

#[test]
fn saved_sources_survive_another_copy() -> R<()> {
    let by = SecretKey::from_bytes([[42; 32]; 2]).public();
    let place = link(&format!("http://127.0.0.1:1/#{by}"))?;
    damaged("sources.json", |home| {
        known::remember(home, &place, &(0, Latest { shelf: None, by, number: 1, list: Print::of(b"list") }))
    })
}
#[test]
fn saved_servers_report_damage_instead_of_a_missing_connection() -> R<()> {
    damaged("servers.json", |home| Server::find(home, "test").map(|_| ()))
}
#[test]
fn saved_queue_survives_dropping_a_server() -> R<()> {
    damaged("sample.keeping", |home| keeping::leave(home, "test"))
}
#[test]
fn saved_guests_are_preserved_but_revoked_after_theft() -> R<()> {
    let tmp = home()?;
    let at = tmp.0.join("guests.json");
    fs::write(&at, "[")?;
    assert!(invite::end_all(&tmp.0)?);
    assert!(!invite::end_all(&tmp.0)?);
    assert!(fs::read_dir(&tmp.0)?.flatten().any(|file| fs::read(file.path()).is_ok_and(|raw| raw == b"[")));
    Ok(())
}
