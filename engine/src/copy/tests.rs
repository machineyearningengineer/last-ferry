//! Only the exact filenames written by a copy or repair are eligible for cleanup.
use super::sweep;
use std::fs;

#[test]
fn sweeping_copy_leftovers_preserves_unrelated_files_at_every_depth() {
    let mut token = [0; 16];
    getrandom::fill(&mut token).unwrap();
    let root = std::env::temp_dir().join(format!("ferry-sweep-{}", crate::answers::hex(&token)));
    fs::create_dir(&root).unwrap();
    let nested = root.join("Book");
    fs::create_dir(&nested).unwrap();
    let keep = [
        ".ferry-draft.part",
        ".ferry-unpack.part",
        ".ferry-.part",
        ".ferry-0.part",
        ".ferry-01.part",
        ".ferry-+1.part",
        ".ferry-4294967296.part",
        ".ferry-1-00.part",
        ".ferry-1-2-3.part",
        ".ferry-1-.part",
        ".ferry-1-18446744073709551616.part",
        ".ferry-123.part.bak",
    ];
    let remove = [".ferry-23.part", ".ferry-23-0.part", ".ferry-23-456.part"];
    for base in [&root, &nested] {
        for name in keep.into_iter().chain(remove) {
            fs::write(base.join(name), b"untouched").unwrap();
        }
    }
    std::os::unix::fs::symlink(".ferry-draft.part", nested.join(".ferry-72.part")).unwrap();
    sweep(&root);
    let mut failures = vec![];
    for base in [&root, &nested] {
        for name in keep {
            if fs::read(base.join(name)).as_deref().ok() != Some(b"untouched") {
                failures.push(base.join(name));
            }
        }
        failures.extend(remove.into_iter().map(|name| base.join(name)).filter(|path| path.exists()));
    }
    let link = nested.join(".ferry-72.part").is_symlink();
    fs::remove_dir_all(&root).unwrap();
    assert!(link);
    assert!(failures.is_empty(), "{failures:?}");
}
