use super::*;

#[test]
fn redelivered_reading_changes_converge_without_moving_a_private_window() -> R<()> {
    let home = Temp::new();
    let sender = Shelf::open(&home.0.join("data"), &home.0.join("books"))?;
    chapter(&sender, &[11, 12, 11, 13])?;
    let book = &sender.works(&[], 1)?[0];
    sender.read_to(book, 3, false)?;
    sender.mark(book, 3, false)?;
    let first = sender.facts()?;
    sender.read_to(book, 2, true)?;
    sender.mark(book, 3, true)?;
    let last = sender.facts()?;
    // A withdrawal can arrive on its own, before or after the earlier full snapshot.
    let (removed, moved): (Vec<_>, Vec<_>) = last.iter().cloned().partition(|f| f.what == "mark");
    assert_eq!(removed.len(), 1);
    assert!(removed[0].value.is_empty());
    let batches = [first.as_slice(), &moved, &removed];
    for [a, b, c] in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let peer = Temp::new();
        let shelf = Shelf::open(&peer.0.join("data"), &peer.0.join("books"))?;
        chapter(&shelf, &[11, 12, 11, 13])?;
        let mut draft = reading(1);
        draft["intent"] = json!("draft");
        draft["primary"]["release"] = json!(book.release);
        draft["draft"] = json!(format!("Local draft {a}{b}{c}"));
        let before = shelf.facts()?;
        let local = save(&shelf, 1, 0, &draft)?;
        assert_eq!(local["available"], true);
        assert_eq!(shelf.facts()?, before);
        for batch in [a, b] {
            shelf.hear(batches[batch])?;
            assert_eq!(shelf.hear(batches[batch])?, 0);
        }
        let incoming = &shelf.works(&[], 1)?[0];
        if c == 2 {
            assert_eq!(shelf.marks_in(incoming)?, [3]);
        }
        if c == 1 {
            assert_eq!(incoming.at.page, Some(3));
        }
        // Deliver the held batch after reopening, followed by another stale snapshot.
        drop(shelf);
        let shelf = Shelf::open(&peer.0.join("data"), &peer.0.join("books"))?;
        shelf.hear(batches[c])?;
        assert_eq!(shelf.hear(&first)?, 0);
        assert_eq!(shelf.facts()?, last);
        let arrived = &shelf.works(&[], 1)?[0];
        assert_eq!(arrived.at.page, Some(2));
        assert!(shelf.marks_in(arrived)?.is_empty());
        assert_eq!(load(&shelf, 1)?, local);
        discard(&shelf, 1, 1)?;
        assert_eq!(shelf.facts()?, last);
        assert_eq!(shelf.hear(&last)?, 0);
        assert_eq!(load(&shelf, 1)?["record"], Value::Null);
    }
    assert_eq!(load(&sender, 1)?["record"], Value::Null);
    Ok(())
}
