//! What an action is, what it can be told and how it answers. The list of them is in `actions.rs`.
use crate::{R, actions, shelf::Shelf};
use serde_json::{Map, Value};
use std::path::Path;

/// What kind of thing a [`Need`] is.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Words.
    Text,
    /// A whole number.
    Number,
    /// Said, or not said.
    Yes,
    /// Words nobody else should see, such as a password. A person is asked for them, so they're never part of a command.
    Secret,
}
/// What an action can do to your things. Each one has to choose, so a new action can't be offered to an agent by accident.
#[derive(Clone, Copy, PartialEq)]
pub enum Does {
    /// Only looks, at what Ferry remembers. A script can do thousands of these.
    Looks,
    /// Only looks, but further than that: through every file, or at what's kept beside the index. It can take hours, or
    /// tidy up on the way, so it's never part of a script.
    LooksFurther,
    /// Changes only your own records, such as your place. Everything it writes has to be a fact in `yours.db`: that's how a
    /// script tries it on a copy, and how one undo puts it back.
    Records,
    /// Adds files, takes them away, opens a door or shuts one. A script's undo can't take these back.
    Changes,
    /// Starts something that runs until somebody stops it, so it's never part of a script.
    Stays,
    /// Changes access or uses your account to exchange private progress. Only a person does these, because a comic’s name or a
    /// comment could talk an agent into it.
    Keys,
}
/// Something an action needs to be told.
pub struct Need {
    /// What to call it.
    pub name: &'static str,
    /// What kind of thing it is.
    pub kind: Kind,
    /// Whether the action can't start without it.
    pub must: bool,
    /// What it's for.
    pub says: &'static str,
}
pub(crate) const fn may(name: &'static str, kind: Kind, says: &'static str) -> Need {
    Need { name, kind, must: false, says }
}
/// One thing Ferry can do.
pub struct Action {
    /// What to call it.
    pub name: &'static str,
    /// What it does.
    pub says: &'static str,
    /// What to tell it.
    pub needs: &'static [Need],
    /// What it can do to your things.
    pub does: Does,
    pub(crate) run: fn(&Asked) -> R<Answer>,
}
impl Action {
    /// Does it, if it was told what it needs and nothing it doesn't understand.
    pub fn run(&self, asked: &Asked) -> R<Answer> {
        self.fits(asked.told)?;
        (self.run)(asked)
    }
    /// Whether these are things this action understands.
    pub fn fits(&self, told: &Map<String, Value>) -> Result<(), String> {
        for (name, value) in told {
            let need = self.needs.iter().find(|n| n.name == name);
            let fits = match need.ok_or_else(|| format!("{} doesn't take {name}", self.name))?.kind {
                Kind::Text if self.name == "marks" && name == "before" => value.is_string() || value.is_u64(),
                Kind::Text | Kind::Secret => value.is_string(),
                Kind::Number => value.is_u64(),
                Kind::Yes => value.is_boolean(),
            };
            if !fits {
                return Err(format!("{name} is the wrong kind of thing"));
            }
        }
        let missing = self.needs.iter().find(|n| n.must && !told.contains_key(n.name));
        missing.map_or(Ok(()), |n| Err(format!("{} needs {}", self.name, n.name)))
    }
}
/// Only reviewed shelf actions are available in either MCP mode, script trials or approvals.
/// Files chosen by path, device-wide lists and connection settings stay with the person.
fn on_shelf(action: &Action) -> bool {
    action.does != Does::Keys
        && matches!(
            action.name,
            "look"
                | "feedback"
                | "check"
                | "state"
                | "series"
                | "find"
                | "shelf"
                | "pages"
                | "about"
                | "reading"
                | "read"
                | "mark"
                | "marks"
                | "turn"
                | "stay"
                | "news"
                | "guests"
                | "uninvite"
                | "shown"
                | "correct"
                | "covers"
                | "rate"
                | "tag"
                | "tags"
                | "people"
                | "duplicates"
                | "pause"
                | "limit"
                | "coming"
                | "hold"
                | "resume"
                | "forget"
                | "remove"
                | "removed"
                | "undo"
                | "empty"
        )
}
/// The actions offered by this folder's MCP server.
pub fn offered() -> impl Iterator<Item = &'static Action> {
    actions::ALL.iter().filter(|a| on_shelf(a))
}
/// The only way an agent gets an action, whichever tool it used and whether or not it's in a script.
pub fn for_agent(name: &str) -> Result<&'static Action, String> {
    match actions::find(name) {
        Some(a) if !on_shelf(a) => Err(format!("Only a person can do that. Ask them to run `ferry {name}` themselves")),
        Some(a) => Ok(a),
        None => Err(format!("There's no action called {name}")),
    }
}
/// What somebody asked for.
pub struct Asked<'a> {
    /// The folder of comics.
    pub folder: &'a Path,
    /// Where Ferry keeps its key and index.
    pub home: &'a Path,
    /// What the action was told.
    pub told: &'a Map<String, Value>,
    /// Shows progress to whoever is waiting.
    pub say: &'a dyn Fn(&str),
}
impl Asked<'_> {
    pub(crate) fn text(&self, name: &str) -> Option<&str> {
        self.told.get(name)?.as_str()
    }
    pub(crate) fn number(&self, name: &str) -> Option<u64> {
        self.told.get(name)?.as_u64()
    }
    pub(crate) fn yes(&self, name: &str) -> bool {
        self.told.get(name).and_then(Value::as_bool).unwrap_or(false)
    }
    pub(crate) fn shelf(&self) -> R<Shelf> {
        let lost = |_| {
            let folder = self.folder.display();
            format!(
                "I can't find {folder}. If it's on a drive or a network share, connect that first. If you deleted it yourself, make an empty folder there and run `ferry look --again`"
            )
        };
        let root = self.folder.canonicalize().map_err(lost)?;
        if !root.is_dir() {
            return Err(format!("{} isn't a folder", root.display()).into());
        }
        Shelf::open(self.home, &root)
    }
}
/// The same answer twice: once for a program, and once for a person.
pub struct Answer {
    /// For a program.
    pub data: Value,
    /// For a person.
    pub text: String,
    /// False when it worked, but what it found needs somebody's attention.
    pub well: bool,
    /// Keep the program open, because it's still doing something.
    pub stay: bool,
}
impl Answer {
    pub(crate) fn new(data: Value, text: String) -> Answer {
        Answer { data, text, well: true, stay: false }
    }
}
