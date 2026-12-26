//! A person can clear reading progress after checking the scope on this shelf.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::many,
};
use serde_json::json;

pub(crate) const FORGET: Action = Action {
    name: "forget-history",
    says: "Preview clearing reading progress for all chapters on this shelf. Bookmarks and remembered entries stay",
    needs: &[may("confirm", Kind::Text, "Clear the previewed progress using its confirmation code")],
    does: Does::Keys,
    run: forget,
};

fn forget(a: &Asked) -> R<Answer> {
    let confirm = a.text("confirm");
    let (count, token) = a.shelf()?.forget_history(&a.home.canonicalize()?, confirm)?;
    let forgotten = if confirm.is_some() { count } else { 0 };
    let chapters = many(count as u64, "chapter");
    let text = if count == 0 {
        "No reading progress to clear on this shelf".into()
    } else if confirm.is_some() {
        format!(
            "Cleared progress for {chapters}. Your bookmarks are still here. Sync your paired devices to clear their copies"
        )
    } else {
        format!(
            "Clear progress for {chapters} on this shelf, including every edition. Copies with identical pages share that progress. Paired devices follow on sync. Bookmarks and remembered entries stay.\nNothing changed. To clear it, repeat this command with --confirm {token}"
        )
    };
    Ok(Answer::new(json!({ "count": count, "confirm": token, "forgotten": forgotten }), text))
}
