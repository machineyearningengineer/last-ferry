//! Trying what a script asks for, without doing any of it. It looks at your shelf as it is. The first time it changes one of
//! your records, it gets a copy of what Ferry remembers, and everything after that happens to the copy. Anything that
//! can't be tried on a copy, such as a download, is only written down.
//!
//! What comes out is a list for a person to approve. `approve.rs` does the rest.
use crate::{
    R,
    action::{Asked, Does, for_agent},
    approve::{Plan, stands},
    shelf::{Fact, Shelf, TrialHome},
};
use serde_json::{Map, Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

/// Looking costs a few milliseconds and changes nothing. A series can have over a thousand chapters, and a script may want
/// to look at each.
pub const LOOKS: usize = 2000;
/// Changes to your own records can be put back, so a script can have as many as it can look things up for.
pub const RECORDS: usize = 2000;
/// Anything else can fetch gigabytes or delete files, and can't be put back. This is as many as somebody will really read
/// before they say yes. One `copy` can already be a whole shelf.
pub const OTHERS: usize = 20;
/// How many lines of the list the agent gets. The person is always shown all of them.
const SHOWN: usize = 100;
/// The longest thing an action in the list can be told. Nothing in the list is cut short, so it can't be endless.
pub const TOLD: usize = 4000;

/// What an action calls a file or a folder it's told about.
pub(crate) const FILES: [&str; 4] = ["folder", "from", "to", "file"];

/// One script being tried.
pub struct Trial {
    folder: PathBuf,
    home: PathBuf,
    until: Instant,
    /// The copy, and what your records were when it was made.
    copy: Option<(TrialHome, Vec<Fact>)>,
    looks: usize,
    records: usize,
    others: Vec<(&'static str, Map<String, Value>)>,
    /// What the shelf was before the script saw any of it.
    began: Option<String>,
    over: Option<String>,
}
impl Trial {
    /// Nothing can be asked for after `until`.
    pub fn new(folder: &Path, home: &Path, until: Instant) -> Trial {
        let (folder, home) = (folder.to_path_buf(), home.to_path_buf());
        Trial { folder, home, until, copy: None, looks: 0, records: 0, others: vec![], began: None, over: None }
    }
    /// Why it had to stop, if it did. Once it has, there's no list, even if the script carried on.
    pub fn over(&self) -> Option<&str> {
        self.over.as_deref()
    }
    /// Ends it. Nothing it asked for waits, whatever it does next.
    pub fn stop(&mut self, why: String) -> Result<Value, String> {
        Err(self.over.insert(why).clone())
    }
    /// One action a script asked for. It goes through the same checks as any other tool.
    pub fn call(&mut self, name: &str, told: Map<String, Value>) -> Result<Value, String> {
        if let Some(why) = &self.over {
            return Err(why.clone());
        }
        if Instant::now() >= self.until {
            return self.stop("The script ran out of time".into());
        }
        let action = for_agent(name)?;
        action.fits(&told)?;
        if self.began.is_none() {
            let began = shelf(&self.folder, &self.home).and_then(|shelf| stands(&shelf, &self.home));
            self.began = Some(began.map_err(|e| e.to_string())?);
        }
        let (count, most, what) = match action.does {
            Does::Looks => (&mut self.looks, LOOKS, "look at more than"),
            Does::Records => (&mut self.records, RECORDS, "change more of your records than"),
            Does::Changes => return self.later(action.name, told),
            Does::LooksFurther => {
                return Err(format!("`{name}` can take a while, so a script can't use it. Run it before, on its own"));
            }
            Does::Stays => return Err(format!("`{name}` keeps running, so a script can't use it")),
            Does::Keys => return Err("Only a person can do that".into()),
        };
        if *count == most {
            return self.stop(format!("One script can't {what} {most} times"));
        }
        *count += 1;
        if action.does == Does::Records && self.copy.is_none() {
            match self.copied() {
                Ok(copy) => self.copy = Some(copy),
                Err(e) => return self.stop(format!("I couldn't make a copy to try this on: {e}")),
            }
        }
        let home = self.copy.as_ref().map_or(&self.home, |(copy, _)| &copy.home);
        let asked = Asked { folder: &self.folder, home, told: &told, say: &|_| {} };
        action.run(&asked).map(|a| a.data).map_err(|e| e.to_string())
    }
    fn later(&mut self, name: &'static str, mut told: Map<String, Value>) -> Result<Value, String> {
        if self.others.len() == OTHERS {
            return self.stop(format!("One script can't ask for more than {OTHERS} things that can't be put back"));
        }
        // Otherwise one could delete what another should have saved, and nobody saw how that one went.
        if let Some((first, _)) = self.others.iter().find(|(first, _)| *first != name) {
            return Err(format!(
                "This script already asks for `{first}`, and that can't be undone. Do `{name}` in another script, after the \
                 person said yes to this one"
            ));
        }
        if told.values().filter_map(Value::as_str).any(|text| text.len() > TOLD) {
            return Err(format!("That's too long to show somebody. {TOLD} letters is the most"));
        }
        // The person may say yes from another folder, so a path is written out in full.
        for (_, at) in told.iter_mut().filter(|(what, _)| FILES.contains(&what.as_str())) {
            if let Some(text) = at.as_str().filter(|text| !text.contains("://")) {
                let full = std::path::absolute(text).map_err(|e| e.to_string())?;
                *at = full.to_str().ok_or("That path isn't text")?.into();
            }
        }
        self.others.push((name, told));
        Ok(json!({ "waiting": true }))
    }
    fn copied(&self) -> R<(TrialHome, Vec<Fact>)> {
        tidy(&self.home)?;
        let mut odd = [0; 4];
        getrandom::fill(&mut odd).map_err(|_| "no random numbers")?;
        let called = format!("{}{:08x}", ours(std::process::id()), u32::from_be_bytes(odd));
        let away = TrialHome { home: self.home.canonicalize()?.join(called) };
        let copy = shelf(&self.folder, &self.home)?.copy_to(&away.home)?;
        let before = copy.facts()?;
        Ok((away, before))
    }
    /// What to tell the agent, and the list for `wait`, if the script asked for any changes.
    pub fn finish(self) -> R<Option<(Value, String)>> {
        if let Some(why) = self.over {
            return Err(why.into());
        }
        let live = shelf(&self.folder, &self.home)?;
        let records = match self.copy {
            Some((copy, before)) => shelf(&self.folder, &copy.home)?.puts(before, &live)?,
            None => vec![],
        };
        if records.is_empty() && self.others.is_empty() {
            return Ok(None);
        }
        let plan = Plan::new(&live, &self.home, records, self.others, &self.began.unwrap_or_default())?;
        let (records, others) = plan.lines(&live)?;
        let cut = records.len().saturating_sub(SHOWN);
        let says = json!({
            "waiting": records.len() + others.len(),
            "can_be_undone": records.iter().take(SHOWN).collect::<Vec<_>>(),
            "not_listed_here": cut,
            "cannot_be_undone": others,
            "next": format!(
                "Nothing has changed yet. Ask the person to run this in a terminal. It shows them the whole list, and how to \
                 say yes to it. Only they can: {}",
                crate::approve::command(&self.folder, &self.home, "")
            )
        });
        Ok(Some((says, plan.text())))
    }
}
/// Leaves a list for a person to say yes to. It replaces the one that was waiting.
pub fn wait(folder: &Path, home: &Path, list: &str) -> R<()> {
    shelf(folder, home)?.set("script", list)
}
fn shelf(folder: &Path, home: &Path) -> R<Shelf> {
    Asked { folder, home, told: &Map::new(), say: &|_| {} }.shelf()
}

const TRIAL: &str = "trial-";
/// How the copies one program makes are called.
fn ours(program: u32) -> String {
    format!("{TRIAL}{program:08x}")
}
/// Deletes the copies of a program that was stopped halfway.
pub fn clear(home: &Path, program: u32) {
    for e in std::fs::read_dir(home).into_iter().flatten().flatten() {
        let its = e.file_name().to_str().is_some_and(|n| n.starts_with(&ours(program)) && n.len() == TRIAL.len() + 16);
        if its && e.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}
/// Deletes copies left by a program that was stopped halfway. None is in use for as long as an hour.
fn tidy(home: &Path) -> R<()> {
    let old = |at: &Path| {
        let age = at.metadata().ok()?.modified().ok().and_then(|at| SystemTime::now().duration_since(at).ok());
        Some(age? > Duration::from_secs(3600))
    };
    for e in std::fs::read_dir(home)?.flatten() {
        let ours = e.file_name().to_str().and_then(|n| n.strip_prefix(TRIAL)).is_some_and(|n| n.len() == 16);
        if ours && e.file_type().is_ok_and(|t| t.is_dir()) && old(&e.path()) == Some(true) {
            std::fs::remove_dir_all(e.path())?;
        }
    }
    Ok(())
}
