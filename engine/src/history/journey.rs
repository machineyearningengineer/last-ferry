//! An offline backup. Inspection is local. Approval names the exact backup, choices, changes and destination.
//! A new process can continue or undo committed batches without needing the original file.
use super::{mihon, open, plan::selective::select};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::most,
    shelf::{quoted, receipts::Receipt},
};
use ferry_core::Print;
use serde_json::json;
use std::{collections::BTreeMap, fmt::Write, os::unix::ffi::OsStrExt, path::Path};

pub(crate) const MIHON: Action = Action {
    name: "mihon",
    says: "Review reading history from a local Mihon backup, bring it in, continue, or undo. No comics are copied",
    needs: &[
        may("list", Kind::Yes, "Show what you've brought in to this shelf from anywhere, newest first"),
        may("file", Kind::Text, "A local Mihon backup to review"),
        may("resolve", Kind::Text, "JSON from row id to a choice id, new or skip. Review again before confirming"),
        may("most", Kind::Number, "Rows to show, up to 500. The default is 50"),
        may("skip", Kind::Number, "Rows to skip in this review. Use next for the next page"),
        may("confirm", Kind::Text, "Apply this preview to the same shelf, using its confirmation code"),
        may("status", Kind::Text, "Check a saved operation without changing it"),
        may("resume", Kind::Text, "Continue the approved operation with this id"),
        may("cancel", Kind::Text, "Stop an unfinished import. Changes already made can still be undone"),
        may("undo", Kind::Text, "Undo within 30 days of finishing or cancelling. Later changes stay"),
        may("batch", Kind::Number, "Maximum entries to change at once. Check status to continue"),
    ],
    does: Does::Keys,
    run: journey,
};
const PROFILE: &str = "history:mihon:0";
const READ: &str = "history.read";
const APPLY: &str = "history.apply";
const UNDO: &str = "history.undo";

fn receipt(operation: &str, effect: &str, job: Receipt) -> Answer {
    let data = json!({"operation":operation, "from":job.from, "effect":effect, "state":job.state, "confirm":"",
        "total":job.total,"committed":job.committed,"undone":job.undone,"skipped":job.skipped,"conflicts":job.conflicts,
        "uncertain":0,"rows":[],"next":0});
    let mut text = format!("{} import {operation}\n{} of {} brought in", job.from, job.committed, job.total);
    match job.state.as_str() {
        "partial" => {
            let _ = write!(text, ". Continue with --resume {operation}");
        }
        "cancelled" => text.push_str(". Cancelled"),
        "undone" | "undoing" => {
            let _ = write!(text, ". Reviewed {} for undo. Kept later changes to {} entries", job.undone, job.conflicts);
        }
        _ => {}
    }
    if job.undone < job.committed {
        let _ = write!(text, "\nUndo with --undo {operation} within 30 days of finishing or cancelling");
    }
    Answer::new(data, text)
}

fn journey(a: &Asked) -> R<Answer> {
    let modes = ["file", "status", "resume", "cancel", "undo"];
    let mut selected: Vec<_> = modes.iter().filter_map(|&m| Some((m, a.text(m)?))).collect();
    if a.yes("list") {
        selected.push(("list", ""));
    }
    let &[(mode, value)] = selected.as_slice() else {
        return Err("Choose a Mihon file, --list or one saved operation".into());
    };
    let confirm = a.text("confirm");
    if mode != "file" && (confirm.is_some() || a.text("resolve").is_some()) {
        return Err("Only a file review uses choices or confirmation".into());
    }
    if !matches!(mode, "file" | "list") && (a.number("skip").is_some() || a.number("most").is_some()) {
        return Err("Only a file review or list uses row numbers".into());
    }
    if mode == "list" && a.number("batch").is_some() {
        return Err("Leave out --batch when listing imports".into());
    }
    let effect = match mode {
        "undo" => UNDO,
        "status" | "list" => READ,
        "file" if confirm.is_none() => READ,
        _ => APPLY,
    };
    if !ferry_integrations::allows(PROFILE, effect) || (effect == READ && !ferry_integrations::preview(PROFILE, READ)) {
        return Err("This version cannot do that with a Mihon backup".into());
    }
    let batch = a.number("batch").unwrap_or(500).clamp(1, 5000) as usize;
    let shelf = a.shelf()?;
    if mode == "list" {
        let from = a.number("skip").unwrap_or_default();
        let count = most(a);
        let mut rows = shelf.history_jobs(from, count + 1)?;
        let next = if rows.len() > count { from.saturating_add(count as u64) } else { 0 };
        rows.truncate(count);
        let mut text = String::from("Saved imports");
        let mut jobs = vec![];
        for (operation, started, job) in rows {
            write!(
                text,
                "\n{operation} {} {started} {} ({} of {} brought in, {} reviewed for undo)",
                job.from, job.state, job.committed, job.total, job.undone
            )?;
            jobs.push(
                json!({"operation":operation,"from":job.from,"started":started,"state":job.state,"total":job.total,
                "committed":job.committed,"undone":job.undone,"skipped":job.skipped,"conflicts":job.conflicts}),
            );
        }
        if jobs.is_empty() {
            text.push_str("\nNo imports on this page");
        }
        if next > 0 {
            write!(text, "\nMore imports with --list --skip {next}")?;
        }
        return Ok(Answer::new(json!({"effect":READ, "jobs":jobs,"next":next}), text));
    }
    if mode != "file" {
        let change = shelf.begin()?;
        let mut job = shelf.history_receipt(value)?;
        shelf.advance_history(value, &mut job, mode, batch)?;
        change.finish()?;
        return Ok(receipt(value, effect, job));
    }

    let raw = open(Path::new(value))
        .map_err(|_| "Choose the original Mihon backup again. It could not be opened or unpacked")?;
    let source = Print::of(&raw);
    let found = mihon::read(&raw)?.ok_or("Choose a Mihon backup with reading history, exported as a .tachibk file")?;
    drop(raw);
    let picks: BTreeMap<String, String> = serde_json::from_str(a.text("resolve").unwrap_or("{}"))
        .map_err(|_| "Give each row id its selected match, new or skip")?;
    let change = shelf.begin()?;
    let snapshot = shelf.history_snapshot()?;
    let from = usize::try_from(a.number("skip").unwrap_or_default()).unwrap_or(usize::MAX);
    let page = from..from.saturating_add(most(a));
    let mut review = select(&shelf.entries()?, found.rows, source, picks.clone(), page)?;
    let home = a.home.canonicalize()?;
    let scope = (
        PROFILE,
        APPLY,
        source.to_string(),
        home.as_os_str().as_bytes(),
        shelf.folder(),
        &snapshot,
        &picks,
        &review.items,
    );
    let operation = Print::of(&serde_json::to_vec(&scope)?).to_string();
    let total = review.items.len();
    let token = if total == 0 || review.uncertain != 0 { "" } else { operation.as_str() };
    if let Some(said) = confirm {
        if token.is_empty() || said != token {
            return Err("This backup, the choices or reading history changed. Review the backup again".into());
        }
        let mut job = shelf.start_history("Mihon", &operation, &mut review.items, review.skipped)?;
        shelf.advance_history(&operation, &mut job, "resume", batch)?;
        change.finish()?;
        return Ok(receipt(&operation, effect, job));
    }
    let (rows, next) = (review.rows, review.next);
    let data = json!({"operation":operation,"state":"awaiting_approval","effect":READ,"confirm":token,
        "total":total,"committed":0,"undone":0,"skipped":review.skipped,"uncertain":review.uncertain,
        "conflicts":0,"rows":rows,"next":next});
    let mut text = format!(
        "Mihon backup. {total} entries would change. {} skipped, {} need a choice. No comics will be copied.",
        review.skipped, review.uncertain
    );
    for row in &rows {
        write!(text, "\n{} {} {}", row["id"], quoted(row["title"].as_str().unwrap_or_default()), row["change"])?;
        for option in row["choices"].as_array().into_iter().flatten() {
            write!(
                text,
                "\n  {} {}, up to {}",
                option["id"],
                quoted(option["title"].as_str().unwrap_or_default()),
                option["upto"]
            )?;
        }
    }
    if next > 0 {
        write!(text, "\nMore rows with --skip {next}")?;
    }
    if review.uncertain > 0 {
        text.push_str("\nUse --resolve to match each row by its id or skip it, then review again.");
    } else if !token.is_empty() {
        write!(text, "\nRepeat with --confirm {token} to bring these in. Undo within 30 days keeps later edits.")?;
    }
    Ok(Answer::new(data, text))
}
