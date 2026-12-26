use super::*;
use crate::{
    shelf::{
        Shelf,
        tests::{Temp, holds, stamp},
    },
    sign,
};
use ferry_core::SecretKey;
use rusqlite::functions::FunctionFlags;
use std::{sync::mpsc::channel, thread};

#[test]
fn a_save_waiting_for_the_final_list_checks_the_committed_book() -> R<()> {
    let t = Temp::new();
    let writer = Shelf::open(&t.0, Path::new("/books"))?;
    let mut reader = writer.again(&t.0)?;
    let key = SecretKey::from_bytes([[1; 32]; 2]);
    let path = Path::new("/books/A.cbz");
    writer.save(path, stamp(1), &holds(&[1, 2, 3]))?;
    sign::publish(&writer, &key, "Mine")?;
    let old = reader.works(&[], 1)?.remove(0);
    writer.save(path, stamp(2), &holds(&[4, 5]))?;

    // Hold the final list inside the signing transaction until SQLite confirms the reader is waiting.
    let (ready, start) = channel();
    let (busy, waiting) = channel();
    let limit = Duration::from_secs(5);
    writer.db.it()?.create_scalar_function("wait_for_reader", 0, FunctionFlags::SQLITE_UTF8, move |_| {
        ready.send(()).map_err(|_| rusqlite::Error::InvalidQuery)?;
        waiting.recv_timeout(limit).map_err(|_| rusqlite::Error::InvalidQuery)?;
        Ok(1)
    })?;
    writer.db.it()?.execute_batch(
        "create temp trigger signing before insert on own
        when new.name = 'library' begin select wait_for_reader(); end;",
    )?;
    let mut again = retry();
    reader.db.db.as_mut().unwrap().busy_handler(Some(move |tries| {
        if tries == 0 {
            let _ = busy.send(());
        }
        again(tries)
    }))?;
    thread::scope(|scope| -> R<()> {
        let save = scope.spawn(move || -> R<()> {
            start.recv_timeout(limit)?;
            let began = Instant::now();
            let error = reader.read_to(&old, 3, false).unwrap_err();
            assert!(error.to_string().contains("chapter changed"), "{error}");
            assert!(began.elapsed() < limit);
            let current = reader.works(&[], 1)?.remove(0);
            reader.read_to(&current, 1, false)?;
            Ok(())
        });
        sign::publish(&writer, &key, "Mine")?;
        save.join().unwrap()
    })?;
    assert_eq!(writer.works(&[], 1)?.remove(0).at.page, Some(1));
    Ok(())
}
