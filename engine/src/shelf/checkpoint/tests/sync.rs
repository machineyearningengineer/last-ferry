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

#[test]
fn duplicate_handoffs_and_wakes_leave_progress_and_both_draft_generations_intact() -> R<()> {
    let temp = Temp::new();
    let home = temp.0.join("home");
    let open = || Shelf::open(&home, &temp.0.join("books"));
    let shelf = open()?;
    chapter(&shelf, &[11, 12, 13])?;
    let book = &shelf.works(&[], 1)?[0];
    let release = book.release.ok_or("no release")?;
    // Three different positions make a mistaken save or substitution observable.
    shelf.read_to(book, 1, false)?;
    shelf.mark(book, 2, false)?;
    let mut reader = reading(2);
    reader["primary"]["release"] = json!(release);
    let local = save(&shelf, 1, 0, &reader)?;
    let mut draft = json!({"version":2,"intent":"draft","primary":{"release":release,"place":"3"},"draft":"first"});
    save(&shelf, 2, 0, &draft)?;
    draft["draft"] = json!("revision still private");
    let edited = save(&shelf, 2, 1, &draft)?;
    let saved = raw(&shelf, 2)?;
    assert!(saved.2.is_some());
    let facts = shelf.facts()?;
    let recipient = ferry_core::Print::of(b"reader");
    let request = json!({"op":"preview","window":2,"revision":2,"recipient":recipient}).to_string();
    let handoff = serde_json::to_vec(&shelf.window_state(&request)?)?;
    let pages = |s: &Shelf, args: Value| {
        let asked =
            crate::action::Asked { folder: &s.root, home: &home, told: args.as_object().unwrap(), say: &|_| {} };
        crate::portable::pages(&asked, s)
    };
    let links = pages(&shelf, json!({"release":release,"portable":true}))?;
    let link = links["pages"][2]["portable"].as_str().ok_or("missing page link")?;
    drop(shelf);

    for _ in 0..2 {
        let shelf = open()?;
        let before = writes(&shelf)?;
        for address in [link, link, &format!("https://reader.invalid/#{link}")] {
            assert_eq!(serde_json::to_vec(&shelf.window_state(&request)?)?, handoff);
            let preview = ferry_continuation::Checkpoint::receive(&handoff, recipient)?;
            assert_eq!(
                serde_json::to_value(&preview)?,
                json!({"version":2,"intent":"preview","primary":draft["primary"]})
            );
            let result = pages(&shelf, json!({"release":address}))?;
            assert_eq!(result["release"], json!(release));
            assert_eq!(result["target_page"], 3);
            assert_eq!(result["page"], 1);
            assert_eq!(result["marks"], json!([2]));
            assert_eq!(load(&shelf, 1)?, local);
            assert_eq!(load(&shelf, 2)?, edited);
            assert_eq!(raw(&shelf, 2)?, saved);
            assert_eq!(shelf.facts()?, facts);
            assert_eq!(writes(&shelf)?, before);
        }
    }
    Ok(())
}
