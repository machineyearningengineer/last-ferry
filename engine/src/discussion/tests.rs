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
    let f = Folder { group: key.public(), dir: tmp.0.join("talk"), identity, row: None };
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
        t.posts.insert(p.id()?, p);
    }
    let p = post(42);
    let id = p.id()?;
    fs::write(f.dir.join(format!("{release}-{id}.comment")), list::seal(&p, &key)?)?;
    let h = History::read(&f)?;
    assert!(t.write(&h, &f, false, |_| Ok(()), |_, _| Ok(post(4097))).is_err());
    t.write(
        &h,
        &f,
        true,
        |_| Ok(()),
        |by, number| Ok(Response { by, number, to: f.group, about: release, comment: id, action: "retract".into() }),
    )?;
    let reopened = Thread::load(&f, release, f.files(Some(release))?.remove(&release).unwrap_or_default())?;
    assert!(reopened.removed.contains(&id));
    assert_eq!(reopened.posts.len(), 1);
    Ok(())
}
