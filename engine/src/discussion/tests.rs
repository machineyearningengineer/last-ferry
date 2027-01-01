use super::*;

pub(super) struct Local(pub(super) PathBuf);
impl Drop for Local {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_full_thread_still_accepts_a_signed_retraction() -> R<()> {
    let root = std::env::temp_dir().join(format!("ferry-capacity-{}", getrandom::u64()?));
    fs::create_dir(&root)?;
    let tmp = Local(root);
    let identity = tmp.0.join("writer");
    disk::make(&identity)?;
    let key = disk::key(&identity)?;
    let f = Folder { group: key.public(), dir: tmp.0.join("talk"), identity };
    fs::create_dir(&f.dir)?;
    let release = Print::of(b"release");
    let mut t = Thread::load(&f, release, vec![])?;
    let post = |number| Comment {
        by: key.public(),
        number,
        to: f.group,
        about: release,
        reply: None,
        page: None,
        place: None,
        pass: None,
        name: "Me".into(),
        say: "Hello".into(),
    };
    for number in 1..=4096 {
        let p = post(number);
        t.posts.insert(Print::of(&serde_json::to_vec(&p)?), p);
    }
    let p = post(42);
    let raw = list::seal(&p, &key)?;
    let (id, _) = ferry_discussion::open::<Comment>(&raw)?;
    assert!(t.posts.contains_key(&id), "The IDs in folders made before this rule have changed");
    fs::write(f.dir.join(format!("{release}-{id}.comment")), raw)?;
    assert!(t.write(false, |_, _| Ok(post(4097))).is_err());
    t.write(true, |by, number| {
        Ok(Response { by, number, to: f.group, about: release, comment: id, action: "retract".into() })
    })?;
    let reopened = Thread::load(&f, release, f.files(Some(release))?.remove(&release).unwrap_or_default())?;
    assert!(reopened.removed.contains(&id));
    assert_eq!(reopened.posts.len(), 1);
    Ok(())
}
