//! Draft only. Never consult the shelf, logs, account, environment or a remote service.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::hex,
};
use serde_json::json;

pub(crate) const DRAFT: Action = Action {
    name: "feedback",
    says: "Prepare a private JSON draft for a person to review. Nothing is sent or saved. Omit names and private details",
    needs: &[
        may("category", Kind::Text, "bug (default), idea or accessibility"),
        Need { name: "observed", kind: Kind::Secret, must: true, says: "What happened, in your words" },
        may("expected", Kind::Secret, "What you expected"),
        may("reproduction", Kind::Secret, "Steps to reproduce"),
        may("workaround", Kind::Secret, "What helped"),
    ],
    does: Does::Looks,
    run: draft,
};

fn field<'a>(asked: &'a Asked, key: &str) -> R<&'a str> {
    let value = asked.text(key).unwrap_or_default();
    if value.len() > 4000 || value.chars().count() > 1000 {
        return Err("Keep each answer to 1,000 characters or fewer".into());
    }
    let text = value.trim();
    let lower = text.to_ascii_lowercase();
    let sensitive = ["://", "ferry:", "@", "\\", "bearer ", "token=", "password=", "secret=", "api_key="];
    if sensitive.iter().any(|part| lower.contains(part))
        || text.split_whitespace().any(|word| {
            word.trim_start_matches(['"', '\'', '(', '[', '=']).starts_with('/')
                || word.contains("~/")
                || word.contains("../")
                || word.split(|c: char| !c.is_ascii_hexdigit()).any(|part| part.len() >= 32)
        })
        || text.chars().any(|c| {
            (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
                || matches!(c, '\u{feff}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        return Err("Remove addresses, file paths, private codes and hidden characters before reviewing".into());
    }
    Ok(text)
}

fn draft(asked: &Asked) -> R<Answer> {
    let category = asked.text("category").unwrap_or("bug");
    if !matches!(category, "bug" | "idea" | "accessibility") {
        return Err("Choose bug, idea or accessibility".into());
    }
    let observed = field(asked, "observed")?;
    if observed.is_empty() {
        return Err("Describe what happened first".into());
    }
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Could not create a draft number")?;
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    let id = hex(&bytes);
    let id = format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]);
    let data = json!({
        "id": id,
        "build": env!("CARGO_PKG_VERSION"),
        "category": category,
        "observed": observed,
        "expected": field(asked, "expected")?,
        "reproduction": field(asked, "reproduction")?,
        "workaround": field(asked, "workaround")?,
    });
    let text = serde_json::to_string_pretty(&data)?;
    if text.len() > 16384 {
        return Err("Shorten the draft to fit 16 KiB".into());
    }
    Ok(Answer::new(data, format!("Local draft. Nothing sent. Review the text for private details.\n{text}")))
}
