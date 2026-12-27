//! Saying yes to what a script wants to do. A script only leaves a list. A person reads it, gives back the code that's
//! printed under it, and exactly that list is done, once. The code changes with each list, so nobody says yes to one and
//! gets another. If anything on it isn't as it was when the script was tried, nothing is done.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, for_agent, may},
    answers::{many, unhex},
    coming, disk, entry, gone, invite, room,
    scan::{self, Look},
    shelf::{Put, Shelf, Stamp, quoted, short, shown},
    sign,
    trial::FILES,
};
use ferry_core::Print;
use serde_json::{Map, Value, json};
use std::{collections::BTreeSet, fmt::Write, fs, path::Path};

pub(crate) const APPROVE: Action = Action {
    name: "approve",
    says: "See what an agent's script wants to change, and say yes to it",
    needs: &[
        may("code", Kind::Text, "Do exactly the list with this code, once"),
        may("undo", Kind::Yes, "Put your own records back as they were before the last script you said yes to"),
    ],
    does: Does::Keys,
    run: approve,
};
/// Another version may read a list differently, so it doesn't carry one on.
const VERSION: &str = match option_env!("FERRY_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
/// None of them look alike.
const LETTERS: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz023456789";

/// Something that can't be put back: an action, what it was told, and what it would touch.
struct Step {
    name: String,
    told: Map<String, Value>,
    touches: BTreeSet<String>,
}
/// A list that waits for somebody to say yes.
pub(crate) struct Plan {
    code: String,
    records: Vec<Put>,
    others: Vec<Step>,
    /// What the shelf was when the script was tried. Only asked when there's something that can't be put back.
    stood: String,
}
impl Plan {
    pub(crate) fn new(
        shelf: &Shelf,
        home: &Path,
        records: Vec<Put>,
        others: Vec<(&'static str, Map<String, Value>)>,
        began: &str,
    ) -> R<Plan> {
        let mut odd = [0; 8];
        getrandom::fill(&mut odd).map_err(|_| "couldn't make a code")?;
        let code = odd.iter().filter_map(|b| LETTERS.get(usize::from(b % 32))).map(|b| char::from(*b)).collect();
        let mut stood = String::new();
        if !others.is_empty() {
            // `remove` looks in the folder first, so it's looked at now too.
            scan::scan(shelf, Look::New, None)?;
            stood = stands(shelf, home)?;
            if stood != began {
                const WHY: &str = "The shelf changed while the script was running, or it had files Ferry hadn't seen yet. Try it again";
                return Err(WHY.into());
            }
        }
        let step = |(name, told): (&str, Map<String, Value>)| {
            Ok(Step { touches: touches(shelf, home, name, &told)?, name: name.into(), told })
        };
        let others = others.into_iter().map(step).collect::<R<_>>()?;
        Ok(Plan { code, records, others, stood })
    }
    pub(crate) fn text(&self) -> String {
        json!({
            "version": VERSION, "code": self.code, "records": self.records.iter().map(Put::json).collect::<Vec<_>>(),
            "others": self.others.iter().map(|s| json!([s.name, s.told, s.touches])).collect::<Vec<_>>(), "stood": self.stood
        })
        .to_string()
    }
    fn read(text: &str) -> Option<Plan> {
        let v: Value = serde_json::from_str(text).ok().filter(|v: &Value| v["version"] == VERSION)?;
        let step = |v: &Value| {
            let touches = v[2].as_array()?.iter().map(|one| Some(one.as_str()?.into())).collect::<Option<_>>()?;
            Some(Step { name: v[0].as_str()?.into(), told: v[1].as_object()?.clone(), touches })
        };
        Some(Plan {
            code: v["code"].as_str()?.into(),
            records: v["records"].as_array()?.iter().map(Put::read).collect::<Option<_>>()?,
            others: v["others"].as_array()?.iter().map(step).collect::<Option<_>>()?,
            stood: v["stood"].as_str()?.into(),
        })
    }
    /// What can be put back, and what can't.
    pub(crate) fn lines(&self, shelf: &Shelf) -> R<(Vec<String>, Vec<String>)> {
        let others = self.others.iter().map(|s| other(shelf, &s.name, &s.told, &self.records)).collect::<R<_>>()?;
        Ok((shelf.listed(&self.records)?, others))
    }
}
/// Everything on this computer that an action in a list could depend on: the shelf, what you remember, what's arriving, what was
/// removed, who's invited and the themes. What a link leads to is on somebody else's.
pub(crate) fn stands(shelf: &Shelf, home: &Path) -> R<String> {
    let root = &shelf.root;
    let note = |n: &coming::Note| format!("{} {} {} {}", n.release, n.asleep, n.held(root), n.from);
    let mut coming: Vec<String> = coming::all(shelf)?.iter().map(note).collect();
    coming.sort();
    let kept = ["guests.json", "look.json"].map(|name| fs::read(home.join(name)).ok().map(|raw| Print::of(&raw)));
    let all = format!(
        "{} {} {} {kept:?}",
        shelf.stands()?,
        coming.join("\n"),
        Vec::from_iter(gone::stands(shelf)?).join("\n")
    );
    Ok(Print::of(all.as_bytes()).to_string())
}
/// Everything one action would take away or put back, and the files it was told about. A list can take an hour, and somebody
/// can change something in the meantime, so this is asked again just before each one starts.
fn touches(shelf: &Shelf, home: &Path, name: &str, told: &Map<String, Value>) -> R<BTreeSet<String>> {
    let text = |what: &str| told.get(what).and_then(Value::as_str).unwrap_or_default();
    let mut all: BTreeSet<String> = match name {
        "remove" => room::stands(shelf, text("id"), told.get("everywhere") == Some(&Value::Bool(true)))?,
        "empty" => gone::stands(shelf)?,
        "undo" => gone::undoes(shelf, text("id"))?.iter().map(|r| r.same.to_string()).collect(),
        "uninvite" => invite::stands(shelf, home, text("name"))?,
        "forget" => {
            coming::all(shelf)?.into_iter().filter(|n| n.is(text("id"))).map(|n| n.release.to_string()).collect()
        }
        _ => BTreeSet::new(),
    };
    for file in FILES {
        if let Some(at) = told.get(file).and_then(Value::as_str) {
            let stamp = fs::metadata(at).ok().map(|m| m.is_file().then(|| Stamp::of(&m)));
            all.insert(format!("{file} {stamp:?}"));
        }
    }
    Ok(all)
}
/// One action and all it was told, with names in place of ids.
fn other(shelf: &Shelf, name: &str, told: &Map<String, Value>, records: &[Put]) -> R<String> {
    let mut line = name.to_string();
    if name == "empty" {
        write!(line, ", {}", gone::told(&gone::waiting(shelf)?))?;
    }
    for (what, value) in told {
        match value {
            Value::Bool(false) => {}
            Value::Bool(true) => write!(line, ", {what}")?,
            Value::String(text) if name == "undo" => {
                write!(line, ", {what}: {}, {}", quoted(text), gone::told(&gone::undoes(shelf, text)?))?;
            }
            Value::String(text) => {
                let title = match (name, what.as_str()) {
                    ("remember", "id") => entry::known(shelf, text)?,
                    (_, "id" | "release" | "series") | ("remember", "not") => known(shelf, text)?,
                    _ => None,
                };
                match title {
                    Some(title) => write!(line, ", {what}: {title}")?,
                    None => write!(line, ", {what}: {}", quoted(text))?,
                }
            }
            value => write!(line, ", {what}: {value}")?,
        }
    }
    // Saying yes to this one is saying yes to those files too.
    if let ("resume", None, Some(id)) = (name, told.get("ahead"), told.get("id").and_then(Value::as_str)) {
        let n = coming::unknown(shelf, id)?;
        if n > 0 {
            write!(line, ", and {} with files this version can't open yet", many(n as u64, "chapter"))?;
        }
    }
    let everywhere = name == "remove" && told.get("everywhere") == Some(&Value::Bool(true));
    if let (true, Some(id)) = (everywhere, told.get("id").and_then(Value::as_str)) {
        let mut names = shelf.told_apart()?.with_places();
        let twins = room::twins(shelf, id)?;
        let more = twins.iter().map(|work| names.work(work)).collect::<R<Vec<_>>>()?;
        if !more.is_empty() {
            write!(line, ", and what has the same pages: {}", more.join(" and "))?;
        }
        let gone: Vec<_> = room::meant(shelf, id)?.into_iter().chain(twins).collect();
        for series in shelf.lose_a_choice(&gone, records)? {
            let name = shelf.told_apart()?.series(&series);
            write!(
                line,
                ", and what's chosen for {name} is written there, so it can read or stay with something else"
            )?;
        }
    }
    let Ok(action) = for_agent(name) else { return Ok(line) };
    // `everywhere` does something else, and it has its own words.
    let instead = action.needs.iter().find(|need| everywhere && need.name == "everywhere");
    Ok(format!("{line}  ({})", instead.map_or(action.says, |need| need.says)))
}
/// What an id is called.
fn known(shelf: &Shelf, id: &str) -> R<Option<String>> {
    if let Some(release) = Print::read(id) {
        if let Some(work) = shelf.work_of(&release)? {
            return shelf.told_apart()?.with_places().work(&work).map(Some);
        }
        if let Some(note) = coming::Note::open(&shelf.root, release) {
            return Ok(Some(format!("{} [{}]", shown(&note.title), short(id))));
        }
    }
    let series = unhex(id).map(|place| shelf.series_at(&place)).transpose()?.flatten();
    let Some(series) = series else { return Ok(None) };
    let mut name =
        format!("{}, {}", shelf.told_apart()?.with_places().series(&series), many(series.chapters, "chapter"));
    if series.works > series.chapters {
        write!(name, " in {}", many(series.works, "edition"))?;
    }
    Ok(Some(name))
}
/// What to type, whatever the folder is called and wherever it's typed.
pub(crate) fn command(folder: &Path, home: &Path, more: &str) -> String {
    let quote = |at: &Path| {
        let full = at.canonicalize().unwrap_or_else(|_| at.to_path_buf());
        format!("'{}'", full.display().to_string().replace('\'', r"'\''"))
    };
    let usual = disk::home().ok().and_then(|usual| usual.canonicalize().ok());
    let data = if home.canonicalize().ok() == usual { String::new() } else { format!(" --data {}", quote(home)) };
    format!("ferry approve{more}{data} {}", quote(folder))
}

fn approve(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    if a.yes("undo") {
        if a.text("code").is_some() {
            return Err("Choose one: --code or --undo".into());
        }
        // A chapter that was moved or copied since can bring a choice along, and undo has to know.
        scan::scan(&shelf, Look::New, None)?;
        sign::noted(&shelf, a.home, None)?;
        let (back, left) = shelf.put_back_all()?;
        let mut text = match back {
            0 => "Nothing to put back".to_string(),
            n => format!("Put back {}", many(n as u64, "record")),
        };
        if left > 0 {
            write!(text, ". I left {} alone, because something there changed since", many(left as u64, "record"))?;
        }
        return Ok(Answer::new(json!({ "back": back, "left": left }), text));
    }
    let Some(waiting) = shelf.own("script")?.filter(|text| !text.is_empty()) else {
        const NONE: &str = "No script is waiting for you";
        if a.text("code").is_some() {
            return Err(format!("{NONE}, so nothing was done").into());
        }
        return Ok(Answer::new(json!({ "waiting": 0 }), NONE.into()));
    };
    let plan =
        Plan::read(&waiting).ok_or("Another version of Ferry made this list. Ask the agent to try its script again")?;
    let (records, others) = plan.lines(&shelf)?;
    let Some(code) = a.text("code") else {
        let mut text = String::from("An agent's script wants to do this. Nothing has changed yet.\n");
        for (what, lines) in [("This can't be undone:", &others), ("This can be undone:", &records)] {
            if !lines.is_empty() {
                write!(text, "\n{what} {}\n  {}\n", lines.len(), lines.join("\n  "))?;
            }
        }
        write!(
            text,
            "\nTo do exactly this, once:\n  {}",
            command(a.folder, a.home, &format!(" --code {}", plan.code))
        )?;
        let data = json!({
            "waiting": records.len() + others.len(), "code": plan.code, "cannot_be_undone": others, "can_be_undone": records
        });
        return Ok(Answer::new(data, text));
    };
    if code != plan.code {
        return Err("That code is for another list. Run `ferry approve FOLDER` to see the one that's waiting".into());
    }
    scan::scan(&shelf, Look::New, None)?;
    // With other actions on the list, any new file at all stops it. Without, one still can, by sharing a choice.
    if plan.others.is_empty() {
        sign::noted(&shelf, a.home, None)?;
    }
    // Less is fine: the one before it may have done some of it already.
    let as_it_was =
        |step: &Step| -> R<bool> { Ok(touches(&shelf, a.home, &step.name, &step.told)?.is_subset(&step.touches)) };
    let same = || {
        let mut same = plan.others.is_empty() || stands(&shelf, a.home)? == plan.stood;
        for step in &plan.others {
            same = same && as_it_was(step)?;
        }
        let why = "Nothing was done. The shelf changed since the script was tried. Ask the agent to try it again";
        if same { Ok(()) } else { Err(why.into()) }
    };
    shelf.approve(&waiting, &plan.records, same)?;
    let mut text = format!("Changed {}", many(records.len() as u64, "record"));
    if !plan.records.is_empty() {
        write!(text, ". To put them back: {}", command(a.folder, a.home, " --undo"))?;
    }
    // From here on nothing is tried twice. If one goes wrong, or says it needs a look, the rest isn't started. What was
    // done already is always said, whatever happens.
    let (mut done, mut wrong, mut why) = (vec![], None, "That one needs a look".to_string());
    for (step, line) in plan.others.iter().zip(&others) {
        let name = &step.name;
        if !done.is_empty() {
            let odd = match scan::scan(&shelf, Look::New, None).and_then(|_| as_it_was(step)) {
                Ok(true) => None,
                Ok(false) => Some("What comes next isn't what you said yes to any more".into()),
                Err(e) => Some(format!("I couldn't look at the shelf again ({e})")),
            };
            if let Some(odd) = odd {
                why = odd;
                break;
            }
        }
        (a.say)(&format!("{line}…"));
        let ran = match for_agent(name) {
            Ok(action) if action.does == Does::Changes => {
                action.run(&Asked { folder: a.folder, home: a.home, told: &step.told, say: a.say })
            }
            _ => Err("a script can't do that".into()),
        };
        match ran {
            Ok(answer) => {
                write!(text, "\n{name}: {}", answer.text)?;
                let well = answer.well;
                done.push(json!({ "action": name, "well": well, "answer": answer.data }));
                if !well {
                    break;
                }
            }
            Err(e) => {
                wrong = Some(e.to_string());
                break;
            }
        }
    }
    let left = others.get(done.len()..).unwrap_or_default();
    if let Some(why) = &wrong {
        write!(text, "\n\nThis one went wrong, and may be half done: {why}\n  {}", left.first().map_or("", |l| l))?;
    }
    let after = left.get(usize::from(wrong.is_some())..).unwrap_or_default();
    if !after.is_empty() {
        write!(text, "\n\n{why}, so these weren't started:\n  {}", after.join("\n  "))?;
    }
    let well = left.is_empty() && done.iter().all(|d| d["well"] == true);
    let data = json!({ "changed": records.len(), "done": done, "wrong": wrong, "not_done": left });
    Ok(Answer { well, ..Answer::new(data, text) })
}
