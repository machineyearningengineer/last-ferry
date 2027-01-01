//! How this ferry is dressed: the theme it wears, the ones somebody added, and the layout. What a theme means is decided
//! in `brand/`. This remembers the choice, in one file you can read.
use crate::{
    R,
    action::may,
    actions::{Action, Answer, Asked, Does, Kind},
    disk,
};
use ferry_look::{Lettering, Look, Theme, Worn};
use serde_json::{Map, Value, json};
use std::{fs, io::Write, path::Path};

pub(crate) const THEME: Action = Action {
    name: "theme",
    says: "The theme and layout you're using, the others there are, and the colours a theme can choose",
    needs: &[may("preview", Kind::Text, "Check a theme file as JSON and see its colours without saving it")],
    does: Does::LooksFurther,
    run: theme,
};
pub(crate) const RESTYLE: Action = Action {
    name: "restyle",
    says: "Change the theme or the layout, everywhere this ferry is shown. A theme that can't be read is refused, and says why",
    needs: &[
        may(
            "theme",
            Kind::Text,
            "A name from `theme`, or a new one as JSON: {\"name\": \"Sea\", \"light\": {\"bg\": \"#e6f0f5\", \"ink\": \"#0a2233\", \"lamp\": \"#ffc845\"}, \"dark\": {...}}. Two colours are enough: {\"name\": \"Sea\", \"paper\": \"#e6f0f5\", \"ink\": \"#0a2233\"}",
        ),
        may("remove", Kind::Text, "Forget a theme you added, by its name"),
        may("covers", Kind::Text, "How big covers are: small, medium or large"),
        may("under", Kind::Text, "What's under a cover: everything, name or nothing"),
        may("shelf", Kind::Text, "How the shelf is laid out: grid, list, flow or spines"),
    ],
    does: Does::Changes,
    run: restyle,
};

/// Each part of the layout, and what it can be. The first is what you get if you don't choose.
const LAYOUT: [(&str, &[&str]); 3] = [
    ("covers", &["medium", "small", "large"]),
    ("under", &["everything", "name", "nothing"]),
    ("shelf", &["grid", "list", "flow", "spines"]),
];
/// Enough for anybody, and few enough to look through.
const MOST: usize = 50;

struct Wardrobe {
    wearing: String,
    mine: Vec<Theme>,
    layout: Map<String, Value>,
}
impl Wardrobe {
    /// A file that's missing or broken is only a look, so it never stops anybody reading. They get the plain one.
    fn open(home: &Path) -> Wardrobe {
        let kept = fs::read(home.join("look.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
        Wardrobe::read(&kept.unwrap_or_default())
    }
    fn read(kept: &Value) -> Wardrobe {
        let mine = kept["mine"].as_array().into_iter().flatten().filter_map(|t| Theme::read(&t.to_string()).ok());
        let layout = LAYOUT.iter().map(|(part, can)| {
            let is = kept["layout"][part].as_str().filter(|is| can.contains(is)).unwrap_or(can[0]);
            (part.to_string(), is.into())
        });
        Wardrobe {
            wearing: kept["wearing"].as_str().unwrap_or("").into(),
            mine: mine.collect(),
            layout: layout.collect(),
        }
    }
    /// Written beside the old one and then swapped, so there's always a whole one.
    fn keep(&self, home: &Path) -> R<()> {
        disk::make(home)?;
        let (at, new) = (home.join("look.json"), home.join("look.json.new"));
        let all = json!({ "wearing": self.wearing, "layout": self.layout, "mine": self.mine });
        let mut f = fs::File::create(&new)?;
        writeln!(f, "{all:#}")?;
        f.sync_all()?;
        Ok(fs::rename(new, at)?)
    }
    /// Every theme there is, and whether you added it. One that breaks the rules isn't there.
    fn all(&self, look: &Look) -> R<Vec<(Worn, bool)>> {
        // Somebody may have named theirs before Ferry came with one called that. They keep theirs.
        let taken = |t: &Theme| self.mine.iter().any(|m| same(&m.name, &t.name));
        let ours = Theme::built_in()?.into_iter().filter(|t| !taken(t)).map(|t| (t, false));
        let all = ours.chain(self.mine.iter().cloned().map(|t| (t, true)));
        Ok(all.filter_map(|(t, mine)| Some((t.wear(look).ok()?, mine))).collect())
    }
    fn is(&self, part: &str) -> &str {
        self.layout.get(part).and_then(Value::as_str).unwrap_or("")
    }
}
/// The one you're wearing. The first is ours, and it's there when yours isn't.
fn worn<'a>(all: &'a [(Worn, bool)], name: &str) -> R<&'a Worn> {
    let found = all.iter().find(|(w, _)| same(&w.name, name)).or(all.first());
    Ok(&found.ok_or("Ferry's own look is missing")?.0)
}
fn same(one: &str, two: &str) -> bool {
    one.to_lowercase() == two.trim().to_lowercase()
}

fn says(kept: &Wardrobe) -> R<Answer> {
    let look = Look::ours()?;
    let all = kept.all(&look)?;
    let now = worn(&all, &kept.wearing)?;
    let names: Vec<&str> = all.iter().filter(|(w, _)| w.name != now.name).map(|(w, _)| w.name.as_str()).collect();
    let layout: Vec<String> = LAYOUT.iter().map(|(part, _)| format!("{part}: {}", kept.is(part))).collect();
    let text = format!("Wearing {}\nAlso here: {}\n{}", now.name, names.join(", "), layout.join(", "));
    let rows: Vec<Value> = all
        .iter()
        .map(|(w, mine)| {
            let mut row = json!(w);
            row["mine"] = (*mine).into();
            row
        })
        .collect();
    let jobs: Map<String, Value> = look.colour.iter().map(|(name, c)| (name.clone(), json!(c.job))).collect();
    // The one you're wearing as a file, to give to somebody else.
    let file = kept.mine.iter().cloned().chain(Theme::built_in()?).find(|t| t.name == now.name);
    let data = json!({ "wearing": now.name, "layout": kept.layout, "file": file, "themes": rows, "colours": jobs });
    Ok(Answer::new(data, text))
}
pub(crate) fn theme(a: &Asked) -> R<Answer> {
    let mut kept = Wardrobe::open(a.home);
    if let Some(file) = a.text("preview") {
        kept.wearing = add(&mut kept, file)?;
        let mut answer = says(&kept)?;
        answer.text = answer.text.replacen("Wearing ", "Previewing ", 1);
        return Ok(answer);
    }
    says(&kept)
}
pub(crate) fn restyle(a: &Asked) -> R<Answer> {
    let mut kept = Wardrobe::open(a.home);
    if a.told.is_empty() {
        return Err("Say what to change. `ferry theme` shows what there is".into());
    }
    if let Some(name) = a.text("remove") {
        let before = kept.mine.len();
        kept.mine.retain(|t| !same(&t.name, name));
        if kept.mine.len() == before {
            return Err(format!("You haven't added a theme called “{name}”").into());
        }
    }
    if let Some(said) = a.text("theme") {
        kept.wearing = if said.trim_start().starts_with('{') { add(&mut kept, said)? } else { pick(&kept, said)? };
    }
    for (part, can) in LAYOUT {
        let Some(is) = a.text(part) else { continue };
        if !can.contains(&is) {
            return Err(format!("{part} can be {}", can.join(", ")).into());
        }
        kept.layout.insert(part.into(), is.into());
    }
    kept.keep(a.home)?;
    says(&kept)
}
fn pick(kept: &Wardrobe, name: &str) -> R<String> {
    let all = kept.all(&Look::ours()?)?;
    let found = all.iter().find(|(w, _)| same(&w.name, name));
    Ok(found
        .map(|(w, _)| w.name.clone())
        .ok_or(format!("There's no theme called “{name}”. `ferry theme` lists them"))?)
}
/// A theme with the same name as one you added takes its place, so changing yours is only adding it again.
fn add(kept: &mut Wardrobe, json: &str) -> R<String> {
    let new = Theme::read(json)?;
    new.wear(&Look::ours()?)?;
    let had = kept.mine.iter().any(|t| same(&t.name, &new.name));
    if !had && Theme::built_in()?.iter().any(|t| same(&t.name, &new.name)) {
        return Err(format!("Ferry comes with a theme called {}. Give yours another name", new.name).into());
    }
    kept.mine.retain(|t| !same(&t.name, &new.name));
    if kept.mine.len() >= MOST {
        return Err(format!("You have {MOST} themes. Remove one first").into());
    }
    kept.mine.push(new.clone());
    Ok(new.name)
}

/// The choice as it's kept, to take along to another computer.
pub(crate) fn kept(home: &Path) -> Value {
    let kept = Wardrobe::open(home);
    json!({ "wearing": kept.wearing, "layout": kept.layout, "mine": kept.mine })
}
/// Wears what came from another computer, if nothing was chosen on this one. Whatever isn't a real theme falls away.
pub(crate) fn take(home: &Path, look: &Value) -> R<()> {
    if home.join("look.json").exists() || !look.is_object() {
        return Ok(());
    }
    let mut new = Wardrobe::read(look);
    new.mine.truncate(MOST);
    new.keep(home)
}

/// The page people see when you share, dressed the way you are. Only colours, corners and words from our own lists go in.
pub(crate) fn page(home: &Path) -> String {
    let kept = Wardrobe::open(home);
    let look = Look::ours().map_err(Into::into).and_then(|l| kept.all(&l));
    let css = look.and_then(|all| {
        let now = worn(&all, &kept.wearing)?;
        let font = match now.lettering {
            Lettering::Ferry => "Commissioner,system-ui,sans-serif",
            Lettering::Device => "system-ui,sans-serif",
            Lettering::Serif => "ui-serif,Georgia,serif",
        };
        Ok(format!("{}:root{{--font:{font}}}", now.css()))
    });
    let layout: Vec<String> = LAYOUT.iter().map(|(part, _)| format!("{part}-{}", kept.is(part))).collect();
    let page = include_str!("web/page.html").replace("{{layout}}", &layout.join(" "));
    page.replace("{{look}}", &css.unwrap_or_default())
}

#[cfg(test)]
mod tests;
