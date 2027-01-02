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
#[test]
fn a_ban_makes_room_to_write_and_a_member_has_a_share() -> R<()> {
    let root = std::env::temp_dir().join(format!("ferry-share-{}", getrandom::u64()?));
    fs::create_dir(&root)?;
    let tmp = Local(root);
    let identity = tmp.0.join("writer");
    disk::make(&identity)?;
    let me = disk::key(&identity)?.public();
    let eve = ferry_core::SecretKey::from_bytes([[7; 32]; 2]).public();
    let mut f = Folder { group: me, dir: tmp.0.join("talk"), identity, row: None };
    fs::create_dir(&f.dir)?;
    let (to, about) = (f.group, Print::of(b"release"));
    let post = |by, number| {
        let (name, say) = ("Me".into(), "Hello".into());
        Comment { by, number, to, about, reply: None, page: None, place: None, pass: None, name, say }
    };
    let full = |by, most| -> R<Thread> {
        let mut t = Thread::load(&f, about, vec![])?;
        for number in 1..=most {
            let p = post(by, number);
            t.posts.insert(p.id()?, p);
        }
        Ok(t)
    };
    let (theirs, mine, nearly) = (full(eve, 4096)?, full(me, 256)?, full(me, 255)?);
    let writes = |t: &Thread, f: &Folder| -> R<bool> {
        Ok(t.write(&History::read(f)?, f, false, |_| Ok(()), |by, number| Ok(post(by, number))).is_ok())
    };
    assert!(!writes(&theirs, &f)?, "the chapter is full");
    f.ban(eve, None)?;
    assert!(writes(&theirs, &f)?, "a ban makes room");
    assert!(writes(&mine, &f)?, "whoever keeps it has no share");
    f.row = Some(json!({ "mine": false }));
    assert!(!writes(&mine, &f)? && writes(&nearly, &f)?, "a member has one");
    Ok(())
}
#[test]
fn what_was_put_aside_in_a_chapter_still_counts_when_you_write() -> R<()> {
    let tmp = Local(std::env::temp_dir().join(format!("ferry-files-{}", getrandom::u64()?)));
    let (dir, identity, about) = (tmp.0.join("talk"), tmp.0.join("writer"), Print::of(b"release"));
    disk::make(&dir)?;
    disk::make(&identity)?;
    let group = disk::key(&identity)?.public();
    let f = Folder { group, dir, identity, row: Some(json!({ "mine": true })) };
    let writes = |files: usize| -> R<Answer> {
        let t = Thread::load(&f, about, vec![f.aside(group).join("one.comment"); files])?;
        let (name, say) = ("Me".into(), "Hello".into());
        t.write(
            &History::read(&f)?,
            &f,
            false,
            |_| Ok(()),
            |by, number| {
                let to = group;
                Ok(Comment { by, number, to, about, reply: None, page: None, place: None, pass: None, name, say })
            },
        )
    };
    assert!(writes(CANDIDATES - ADMISSION).is_err_and(|e| e.to_string().contains("full")));
    writes(CANDIDATES - ADMISSION - 1).map(|_| ())
}
