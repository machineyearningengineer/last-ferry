//! A person can clear reading progress after checking the scope on this shelf.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::many,
};
use serde_json::json;

pub(crate) const FORGET: Action = Action {
    name: "forget-history",
    says: "Preview clearing reading progress for all chapters on this shelf, and the reading stats kept here. Bookmarks and remembered entries stay",
    needs: &[may("confirm", Kind::Text, "Clear the previewed progress using its confirmation code")],
    does: Does::Keys,
    run: forget,
};

fn forget(a: &Asked) -> R<Answer> {
    let confirm = a.text("confirm");
    let shelf = a.shelf()?;
    let (count, token, stats) = shelf.forget_history(&a.home.canonicalize()?, confirm)?;
    let owed = confirm.is_some() && shelf.still_there()?;
    let forgotten = if confirm.is_some() { count } else { 0 };
    let chapters = many(count as u64, "chapter");
    // They were only ever on this device, so there's nothing to sync.
    let too = if stats { " Your reading stats for this shelf go too, and can’t come back." } else { "" };
    let mut text = if count == 0 && !stats {
        "No reading progress to clear on this shelf".into()
    } else if count == 0 && confirm.is_some() {
        "Cleared your reading stats for this shelf. There was no reading progress to clear".into()
    } else if count == 0 {
        format!(
            "There’s no reading progress to clear on this shelf, but there are reading stats. They can’t come back.\nNothing changed. To clear them, repeat this command with --confirm {token}"
        )
    } else if confirm.is_some() {
        format!(
            "Cleared progress for {chapters}{}. Your bookmarks are still here. Sync your paired devices to clear their copies",
            if stats { ", and your reading stats for this shelf" } else { "" }
        )
    } else {
        format!(
            "Clear progress for {chapters} on this shelf, including every edition. Copies with identical pages share that progress. Paired devices follow on sync. Bookmarks and remembered entries stay.{too}\nNothing changed. To clear it, repeat this command with --confirm {token}"
        )
    };
    if owed {
        text += ". What you forgot is still in Ferry’s files, because another program is using them. Ferry tries again each time it opens this shelf";
    }
    Ok(Answer::new(
        json!({ "count": count, "confirm": token, "forgotten": forgotten, "stats": stats, "owed": owed }),
        text,
    ))
}
