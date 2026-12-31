#![allow(clippy::unwrap_used)] // a crash in a test is a failed test
use super::{unpack::yours, *};
use proptest::prelude::*;

fn scratch(name: &str) -> (PathBuf, File) {
    let at = std::env::temp_dir().join(format!("ferry-pack-{name}-{}", std::process::id()));
    let _ = fs::remove_file(&at);
    let file = OpenOptions::new().read(true).write(true).create_new(true).open(&at).unwrap();
    (at, file)
}

#[test]
fn a_name_can_only_stay_inside() {
    for good in ["a.cbz", "Night Garden/Chapter 1.cbz", "夜/1.png", "a/ComicInfo.xml", "old.cbr"] {
        assert!(safe(good).is_some(), "{good}");
    }
    let bad = ["../a.cbz", "/a.cbz", "a/../../b.cbz", ".a.cbz", ".ferry/a.cbz", "a/.b/c.cbz", "a\\b.cbz", "a\n.cbz"];
    for bad in bad.into_iter().chain(["run.sh", "Free Comic.app/Contents/MacOS/x", "", "a", "./.zshrc"]) {
        assert!(safe(bad).is_none(), "{bad}");
    }
}

#[test]
fn a_stranger_can_only_add_what_is_about_comics() {
    let row = |what: &str, at: i64| json!(["00".repeat(32), what, 1, "1", at]);
    let far = 1i64 << 52;
    let all = [
        "place", "when", "done", "mark", "star", "jot", "jotted", "kept-in", "private", "gone", "ferry", "name", "on",
        "new",
    ];
    let kept = yours(&json!({ "yours": all.map(|what| row(what, far)) }));
    assert_eq!(kept.iter().map(|f| f.what.as_str()).collect::<Vec<_>>(), YOURS);
    let rest = [&piles::WHAT[..], &liked::WHAT].concat();
    let more = yours(&json!({ "yours": rest.iter().map(|what| row(what, far)).collect::<Vec<_>>() }));
    assert_eq!(more.len(), rest.len());
    assert!(kept.iter().all(|f| f.at < far), "nothing comes from the future");
    let shares = json!({ "yours": [["00", "private", 1, "", 1], ["00", "private", 0, "7", 1], ["70726976617465", "private", 1, "x", 1]] });
    assert!(yours(&shares).is_empty(), "a pack shared something you keep private");
}

#[test]
fn a_pack_past_four_gigabytes_is_read_back() {
    let (at, file) = scratch("wide");
    let mut zip = zip::Zip::new(&file).unwrap();
    // The disk isn't asked for the empty part, so this takes no room.
    let skip = 5_000_000_000u64;
    zip.put("big.cbz", skip, |pen| {
        pen.leave(skip);
        Ok(())
    })
    .unwrap();
    zip.put("small.cbz", 3, |pen| Ok(pen.write_all(b"abc")?)).unwrap();
    assert!(zip.put("never", 3, |_| Err("no".into())).is_err());
    zip.put("last", 1, |pen| Ok(pen.write_all(b"z")?)).unwrap();
    zip.finish().unwrap();
    let all = zip::list(&file).unwrap();
    assert_eq!(
        all.iter().map(|e| (e.name.as_str(), e.size)).collect::<Vec<_>>(),
        [("mimetype", 25), ("big.cbz", skip), ("small.cbz", 3), ("last", 1)]
    );
    assert_eq!(zip::read(&file, all[2].start, 3).unwrap(), b"abc");
    fs::remove_file(at).unwrap();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]
    /// Whatever is in a file, and wherever its pages are or seem to be, it comes back the same.
    #[test]
    fn any_file_comes_back(parts in prop::collection::vec((prop::collection::vec(any::<u8>(), 0..900), 0..4usize, 0..12000usize), 0..5), jpeg: bool, name in "[a-z]{1,8}") {
        // Noise, whole pages, pages cut short, and the marks a page is made of.
        let page = include_bytes!("../../../ferry/page.jpg");
        let bytes: Vec<u8> = parts.iter().flat_map(|(noise, kind, cut)| match kind {
            0 => noise.clone(),
            1 => page.to_vec(),
            2 => page[..page.len().min(*cut)].to_vec(),
            _ => noise.iter().map(|b| [0xff, 0xd8, 0xda, 0xd9, 0, 2, 0xe0, *b][usize::from(b % 8)]).collect(),
        }).collect();
        let (at, file) = scratch(&format!("any-{name}"));
        let bytes = if jpeg { [&[0xff, 0xd8, 0xff], &bytes[..]].concat() } else { bytes };
        file.write_all_at(&bytes, 0).unwrap();
        let (mut out, mut seen) = (vec![], Vec::<u8>::new());
        small::shrink(&disk::Bytes(&file, bytes.len() as u64), &mut out, |b| seen.extend(b)).unwrap();
        prop_assert_eq!(&seen, &bytes);
        file.set_len(0).unwrap();
        file.write_all_at(&out, 0).unwrap();
        seen.clear();
        small::grow(&file, 0, out.len() as u64, &mut |b| { seen.extend(b); Ok(()) }).unwrap();
        prop_assert_eq!(&seen, &bytes);
        fs::remove_file(at).unwrap();
    }
    /// Arbitrary input never crashes grow. A ZIP with no entries cannot open as a pack.
    #[test]
    fn nonsense_is_safe(bytes in prop::collection::vec(any::<u8>(), 0..400), name in "[a-z]{1,8}") {
        let (at, file) = scratch(&format!("odd-{name}"));
        file.write_all_at(&bytes, 0).unwrap();
        let _ = small::grow(&file, 0, bytes.len() as u64, &mut |_| Ok(()));
        file.write_all_at(&[b"PK\x05\x06", &bytes[..bytes.len().min(18)], &[0; 18]].concat()[..22], bytes.len() as u64).unwrap();
        prop_assert!(zip::list(&file).is_none_or(|all| all.is_empty()));
        prop_assert!(open(&file).is_err());
        fs::remove_file(at).unwrap();
    }
}

#[test]
fn restoring_a_pack_cannot_clear_reading_progress() {
    for what in ["place", "done", "mark"] {
        let row = |value: &str| json!(["00".repeat(32), what, 1, value, 42]);
        let kept = yours(&json!({"yours": [row(""), row("1")]}));
        assert_eq!(kept.len(), 1, "{what}");
        assert_eq!(kept[0].value, "1");
    }
}

#[test]
fn even_empty_files_need_room_for_their_names_and_the_manifest() -> R<()> {
    let (path, file) = scratch("space");
    let root = Path::new("comics");
    let mut zip = zip::Zip::new(&file)?;
    let mut rows = vec![];
    let mut files = vec![];
    let about = json!({"files": [], "yours": ["a".repeat(10000)]});
    for n in 0..1000 {
        let name = format!("夜/{n} \"a\".jpg");
        zip.put(&format!("{PLAIN}{name}"), 0, |_| Ok(()))?;
        rows.push(json!([name, Print::of(&[]).to_string(), 0, AS_IT_WAS]));
        files.push((root.join(name), Stamp { size: 0, changed: 0, touched: 0, inode: 0 }));
    }
    let needed = space(root, &files, &about)?;
    let mut manifest = about;
    manifest["files"] = Value::Array(rows);
    let data = manifest.to_string();
    zip.put(ABOUT, data.len() as u64, |pen| Ok(pen.write_all(data.as_bytes())?))?;
    let actual = zip.finish()?;
    fs::remove_file(path)?;
    assert!(actual > 100_000 && needed >= actual);
    Ok(())
}
