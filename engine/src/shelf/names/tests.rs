use super::*;
use crate::shelf::tests::{Temp, holds, stamp};

#[test]
fn a_search_spelling_never_renames_a_book_or_displaces_its_literal_match() -> R<()> {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics"))?;
    for (n, name) in ["さくら", "Sakura", "Sakura by night", "Сакура"].into_iter().enumerate() {
        shelf.save(Path::new(&format!("/comics/{name}/Chapter 1.cbz")), stamp(1), &holds(&[n as u32]))?;
    }
    shelf.save(Path::new("/comics/海 Moon/Chapter 1.cbz"), stamp(1), &holds(&[41]))?;
    assert_eq!(shelf.fitting("moon", Sees::You)?.len(), 1, "the same name matched in both indexes");
    assert_eq!(shelf.fitting("hai moon", Sees::You)?.len(), 1);
    assert_eq!(shelf.db.one("select count(*) from to_spell", [], |r| r.get::<_, i64>(0))?, Some(0));
    let names = |words| -> R<Vec<_>> {
        let (hits, guess) = shelf.find(words, 8)?;
        assert!(!guess);
        Ok(hits.into_iter().map(|h| h.series.title).collect())
    };
    assert_eq!(names("sakura")?, ["Sakura", "Sakura by night", "さくら", "Сакура"]);
    assert_eq!(names("s")?, ["Sakura", "Sakura by night"]);
    assert_eq!(names("さくら")?, ["さくら"]);
    assert_eq!(names("Сакура")?, ["Сакура"]);
    assert_eq!(names("by sak")?, ["Sakura by night"]);
    assert_eq!(names("kura")?.len(), 4);
    assert_eq!(shelf.named("sakura", &[Kind::Series], Sees::You)?.len(), 4);
    shelf.forget(Path::new("/comics/さくら/Chapter 1.cbz"))?;
    assert_eq!(names("sakura")?.len(), 3);
    Ok(())
}

#[test]
fn older_writers_and_an_interrupted_upgrade_keep_original_names_and_progress() -> R<()> {
    let t = Temp::new();
    let open = || Shelf::open(&t.0, Path::new("/comics"));
    let shelf = open()?;
    let file = Path::new("/comics/밤바다/1.cbz");
    shelf.save(file, stamp(1), &holds(&[1, 2]))?;
    crate::sign::publish(&shelf, &ferry_core::SecretKey::from_bytes([[1; 32]; 2]), "Mine")?;
    let work = shelf.works(&[], 1)?.remove(0);
    shelf.read_to(&work, 1, false)?;
    shelf.mark(&work, 2, false)?;
    let before = shelf.facts()?;
    let part = shelf.series(&[], 1)?[0].id;
    // Recreate what the previous version wrote, with only the original search pieces.
    let older = |shelf: &Shelf, title: &str| -> R<()> {
        let folded = fold(title);
        shelf.db.run(
            "insert into name(part, kind, shown, folded) values(?, ?, ?, ?)",
            params![part, Kind::Also as i64, title, folded],
        )?;
        let id = shelf.db.last_id();
        let text = pieces(&folded).iter().map(|p| hex(p.as_bytes())).collect::<Vec<_>>().join(" ");
        shelf.db.run("insert into piece(rowid, text) values(?, ?)", params![id, text])?;
        shelf.db.run("insert into said values(?, ?)", params![work.id, id])?;
        Ok(())
    };
    let file = t.0.join(format!("{}-{}.db", shelf.folder(), crate::shelf::db::shape()));
    let mut fixture = rusqlite::Connection::open(&file)?;
    fixture.execute_batch("drop trigger spell_name; drop table to_spell;")?;
    let change = shelf.begin()?;
    for n in 0..260 {
        older(&shelf, &format!("海 {n}"))?;
    }
    older(&shelf, "キツネ")?;
    change.finish()?;
    drop(shelf);
    // Start two writers without the usual outer directory lock. Each sees one complete migration.
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let upgrade = || -> R<()> {
            start.wait();
            letters::upgrade(&mut rusqlite::Connection::open(&file)?)
        };
        let also = scope.spawn(upgrade);
        upgrade()?;
        also.join().map_err(|_| "second migration panicked")?
    })?;
    let shelf = open()?;
    assert_eq!(shelf.find("kitsune", 1)?.0[0].name, "キツネ");
    assert_eq!(shelf.find("hai 259", 1)?.0[0].name, "海 259");
    let writes = fixture.total_changes();
    letters::upgrade(&mut fixture)?;
    assert_eq!(fixture.total_changes(), writes, "reopening rewrote search pieces");
    assert_eq!(shelf.find("bambada", 1)?.0[0].series.title, "밤바다");
    older(&shelf, "Δράκος")?;
    let blocked = "create trigger stop_spell before delete on to_spell begin select raise(abort, 'pause'); end";
    fixture.execute_batch(blocked)?;
    assert!(open().is_err());
    fixture.execute_batch("drop trigger stop_spell")?;
    drop(shelf);
    let shelf = open()?;
    assert_eq!(shelf.find("drakos", 1)?.0[0].name, "Δράκος");
    assert_eq!(shelf.find("Δράκος", 1)?.0[0].name, "Δράκος");
    assert_eq!(shelf.facts()?, before);
    assert_eq!(shelf.works(&[], 1)?[0].at.page, Some(1));
    assert_eq!(shelf.marks_in(&work)?, [2]);
    Ok(())
}

#[test]
fn latin_reading_typos_are_guesses_only_when_nothing_fits() -> R<()> {
    let t = Temp::new();
    let shelf = Shelf::open(&t.0, Path::new("/comics"))?;
    let add = |title: &str, id| shelf.save(Path::new(&format!("/comics/{title}/1.cbz")), stamp(1), &holds(&[id]));
    add("さくら", 1)?;
    add("Сакура", 2)?;
    let search = |words| -> R<_> {
        let (hits, guess) = shelf.find(words, 8)?;
        Ok((hits.into_iter().map(|hit| hit.series.title).collect::<BTreeSet<_>>(), guess))
    };
    for typo in ["sakrua", "sakra", "sakoura"] {
        assert_eq!(search(typo)?, (["さくら".into(), "Сакура".into()].into(), true), "{typo}");
    }
    add("Sakrua", 3)?;
    assert_eq!(search("sakrua")?, (["Sakrua".into()].into(), false));
    Ok(())
}
