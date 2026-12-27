use super::*;
use ferry_core::{
    Print, SecretKey,
    archive::{SEAL, Writer},
    format::{File, Release},
    list,
};

fn edition(folder: &Path, pages: &[u8], number: u64, replaces: Option<Print>) -> R<(Print, std::path::PathBuf)> {
    let key = SecretKey::from_bytes([[7; 32]; 2]);
    let mut archive = Writer::default();
    let mut data = vec![];
    let mut files = vec![];
    for (i, n) in pages.iter().enumerate() {
        let page = picture(*n);
        files.push(File {
            print: Print::of(&page),
            kind: ferry_core::Picture::Png.into(),
            bytes: page.len() as u64,
            wide: Some(800),
            tall: Some(1200),
            whole: None,
            alt: None,
        });
        data.extend(archive.add(&format!("{i:03}.png"), &page)?);
        data.extend(page);
    }
    let signed = list::seal(
        &Release {
            by: key.public(),
            title: "Chapter 1".into(),
            files,
            number,
            replaces,
            note: None,
            was: None,
            docks: vec![],
            about: None,
        },
        &key,
    )?;
    let id = Print::of(&signed);
    data.extend(archive.add(SEAL, &signed)?);
    data.extend(signed);
    data.extend(archive.finish()?);
    std::fs::create_dir_all(folder)?;
    let path = folder.join(format!("Chapter 1 ({id}).cbz"));
    std::fs::write(&path, data)?;
    Ok((id, path))
}

#[test]
fn a_missing_page_offers_one_verified_revision_without_moving_the_window() -> R<()> {
    let temp = Temp::new();
    let s = &Shelf::open(&temp.0.join("home"), &temp.0.join("comics"))?;
    let folder = s.root.join("River");
    let (old, first) = edition(&folder, &[11, 12, 11], 1, None)?;
    let (new, second) = edition(&folder, &[12, 11, 14], 2, Some(old))?;
    crate::scan::scan(s, crate::scan::Look::New, None)?;
    crate::sign::publish(s, &SecretKey::from_bytes([[7; 32]; 2]), "Mine")?;
    let mut record = reading(2);
    record["primary"]["release"] = json!(old);
    assert_eq!(save(s, 1, 0, &record)?["available"], true);
    let original = raw(s, 1)?;
    let before = writes(s)?;
    let exact = load(s, 1)?;
    assert!(exact.get("alternative").is_none());
    let away = temp.0.join("away");
    std::fs::rename(&first, &away)?;
    let result = load(s, 1)?;
    assert_eq!(result["available"], false);
    assert_eq!(result["record"], record);
    assert_eq!(result["alternative"], json!({"release":new, "place":"1"}));
    assert_eq!(load(s, 1)?, result);
    std::fs::remove_file(second)?;
    assert!(load(s, 1)?.get("alternative").is_none());
    assert_eq!(raw(s, 1)?, original);
    assert_eq!(writes(s)?, before);
    // Moving a file back can change its metadata. Reindex it as a real
    // returning file before asking the read-only resolver to use it.
    std::fs::rename(away, first)?;
    crate::scan::scan(s, crate::scan::Look::New, None)?;
    let before = writes(s)?;
    assert_eq!(load(s, 1)?, exact);
    assert_eq!(raw(s, 1)?, original);
    assert_eq!(writes(s)?, before);
    Ok(())
}

#[test]
fn ambiguous_editions_and_lost_files_never_become_recovery_choices() -> R<()> {
    let temp = Temp::new();
    let s = &Shelf::open(&temp.0.join("home"), &temp.0.join("comics"))?;
    let folder = s.root.join("River");
    let (old, first) = edition(&folder, &[11, 12], 1, None)?;
    edition(&folder, &[12, 11], 2, Some(old))?;
    edition(&folder, &[14, 12, 11], 3, Some(old))?;
    crate::scan::scan(s, crate::scan::Look::New, None)?;
    crate::sign::publish(s, &SecretKey::from_bytes([[7; 32]; 2]), "Mine")?;
    let mut record = reading(2);
    record["primary"]["release"] = json!(old);
    let exact = save(s, 1, 0, &record)?;
    assert_eq!(exact["available"], true);
    std::fs::remove_file(first)?;
    let mut expected = exact;
    expected["available"] = json!(false);
    assert_eq!(load(s, 1)?, expected);
    crate::scan::scan(s, crate::scan::Look::New, None)?;
    let missing = load(s, 1)?;
    assert_eq!(missing["available"], false);
    assert!(missing.get("alternative").is_none());
    assert_eq!(missing["record"], record);
    Ok(())
}
