//! Your publisher name, and what you say about yourself beside it. The name is the one your shelf has already.
use super::{State, folder};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    disk,
    line::{Line, Place, Stop},
    shelf::Shelf,
    sign, web,
};
use ferry_core::{
    PublicKey,
    format::Latest,
    http::Thing,
    list::{self, List},
};
use serde_json::json;

pub(crate) const PROFILE: Action = Action {
    name: "profile",
    says: "Your publisher name and profile, and where you put what you published. With nothing else it only shows them",
    needs: &[
        may("name", Kind::Text, "The name people see, on your shelf and on what you publish"),
        may("about", Kind::Text, "One line about you"),
        may("links", Kind::Text, "Up to five web addresses, with a space between them"),
        may("at", Kind::Text, "The web address of the folder you published to"),
        may("try", Kind::Yes, "See if a reader could open that address now"),
    ],
    does: Does::Keys,
    run: profile,
};

/// The most letters in the line about you, and how many links there can be, and how long.
const ABOUT: usize = 300;
const LINKS: usize = 5;
const LINK: usize = 200;
/// What a shelf is called until somebody gives it a name.
const UNNAMED: &str = "My shelf";

/// One line of somebody's words, with nothing in it that hides or turns the rest. Nothing, if there's nothing left.
pub(crate) fn line(text: &str, most: usize) -> Option<String> {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let words = text.split(|c: char| c.is_whitespace() || odd(c)).filter(|word| !word.is_empty());
    let line: String = words.collect::<Vec<_>>().join(" ").chars().take(most).collect();
    Some(line.trim_end().to_string()).filter(|line| !line.is_empty())
}
/// A link somebody can look at before they open it: HTTPS, with no login in it, in plain letters.
fn fine(link: &str) -> bool {
    let plain = link.len() <= LINK && link.bytes().all(|b| b.is_ascii_graphic() && !b"<>\"\\^`{|}".contains(&b));
    let uri = link.parse::<ureq::http::Uri>().ok().filter(|_| plain && link.starts_with("https://"));
    uri.is_some_and(|uri| uri.authority().is_some_and(|on| !on.host().is_empty() && !on.as_str().contains('@')))
}
/// What a reader is shown of somebody's profile, whatever they signed.
pub(crate) fn shown(about: Option<&str>, links: &[String]) -> (String, Vec<String>) {
    let links = links.iter().filter(|link| fine(link)).take(LINKS).cloned().collect();
    (about.and_then(|about| line(about, ABOUT)).unwrap_or_default(), links)
}
/// The start of a key, which is how two people with one name are told apart.
pub(crate) fn short(key: &str) -> String {
    let all: Vec<char> = key.chars().take(12).collect();
    all.chunks(4).map(|four| four.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}
/// The name you publish under, once you've chosen one.
pub(super) fn name(shelf: &Shelf) -> R<Option<String>> {
    Ok(shelf.own("name")?.and_then(|name| line(&name, 100)).filter(|name| name != UNNAMED))
}
/// What somebody calls themselves, if we've ever seen their shelf.
pub(crate) fn heard(shelf: &Shelf, key: &str) -> R<Option<String>> {
    Ok(shelf.own(&format!("heard {key}"))?.and_then(|said| line(said.split_once(' ')?.1, 100)))
}

fn profile(a: &Asked) -> R<Answer> {
    let (shelf, key) = (a.shelf()?, disk::key(a.home)?);
    let _turn = disk::turn(a.home, "published")?;
    let (by, mut state) = (key.public(), State::read(a.home)?);
    let was = (name(&shelf)?, state.about.clone(), state.links.clone());
    if let Some(said) = a.text("about") {
        if said.chars().count() > ABOUT {
            return Err(format!("Keep it to {ABOUT} letters").into());
        }
        state.about = line(said, ABOUT).unwrap_or_default();
    }
    if let Some(said) = a.text("links") {
        let links: Vec<String> = said.split_whitespace().map(String::from).collect();
        if let Some(odd) = links.iter().find(|link| !fine(link)) {
            return Err(format!("{odd} can’t be used. A link starts with https:// and is in plain letters").into());
        }
        if links.len() > LINKS {
            return Err(format!("There’s room for {LINKS} links").into());
        }
        state.links = links;
    }
    if let Some(said) = a.text("at") {
        // Somebody may paste the whole link, or the address of the page.
        let said = said.split(['#', '?']).next().unwrap_or_default().trim();
        let said = said.strip_suffix("index.html").unwrap_or(said);
        state.at = if said.is_empty() { String::new() } else { web::address(said)? };
    }
    if let Some(said) = a.text("name") {
        let name = line(said, 100).filter(|name| name != UNNAMED).ok_or("Choose a name")?;
        sign::publish(&shelf, &key, &name)?;
    }
    state.keep(a.home)?;
    let now = name(&shelf)?;
    // What's in the folder says who you are too. If it's gone to a host and isn't here any more, the next time does it.
    let (mut old, mut why) = (false, None);
    let changed = was != (now.clone(), state.about.clone(), state.links.clone()) && !state.to.is_empty();
    if let Some(name) = now.as_ref().filter(|_| changed) {
        why = folder::again(a, &shelf, &mut state, &key, name).err().map(|e| e.to_string());
        old = why.is_none();
        state.keep(a.home)?;
    }
    let works = if a.yes("try") { Some(tried(&state, by)) } else { None };
    let link = state.link(by);
    let mut text = format!("{} ({})", now.as_deref().unwrap_or("No name yet"), short(&by.to_string()));
    for said in [&state.about, &state.links.join("\n")].into_iter().filter(|said| !said.is_empty()) {
        text += &format!("\n{said}");
    }
    if let Some(link) = &link {
        text += &format!("\n\nYour link: {link}");
    }
    if old {
        text += &format!("\n\n{} was signed again. Put it on your web host again", state.to);
    }
    if let Some(why) = &why {
        text += &format!("\n\nWhat you published still has your old profile. {why}");
    }
    if let Some(works) = &works {
        text += &format!("\n\n{}", works.as_ref().map_or_else(ToString::to_string, |()| "A reader can open it".into()));
    }
    text += &format!("\n\nYour publisher key is in {}", a.home.join("key").display());
    let tried = works.map(|works| works.map_or_else(|e| e.to_string(), |()| String::new()));
    let data = json!({
        "name": now, "key": by.to_string(), "short": short(&by.to_string()), "about": state.about, "links": state.links,
        "at": address(&state.at, by), "link": link, "to": state.to, "chapters": state.all.len(), "signed": old, "why": why,
        "tried": tried, "kept": a.home.join("key").display().to_string(), "spare": a.home.join("spare").exists(),
    });
    Ok(Answer::new(data, text))
}
/// An address as you'd type it.
fn address(at: &str, by: PublicKey) -> String {
    let link = if at.is_empty() { String::new() } else { web::link(at, by) };
    link.split(['#', '?']).next().unwrap_or_default().into()
}
/// Asks that address what a reader would.
fn tried(state: &State, by: PublicKey) -> R<()> {
    if state.at.is_empty() {
        return Err("Say what address you put it at first".into());
    }
    let to = Place { host: state.at.clone(), fallback: None, by, lock: 0, plain: true, way: None };
    let raw = Line::new(to).get(Thing::Newest(by), Latest::MOST).map_err(|e| {
        let why = match e.downcast_ref::<Stop>() {
            Some(Stop::Missing) => "the folder isn’t at that address".to_string(),
            _ => e.to_string(),
        };
        format!("Ferry can’t read it there yet: {why}. Check that everything in the folder is there")
    })?;
    let latest: Latest = list::open(&raw, by).map_err(|_| "Something else is at that address")?;
    if latest.number < state.number {
        return Err("An older copy is there. Put the folder there again".into());
    }
    Ok(())
}
