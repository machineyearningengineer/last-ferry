//! Being reached from another home. It's off until the owner turns it on for a shelf.
//!
//! Most homes share one address, and their router drops whoever calls it. So Ferry asks the router to let calls through to
//! one port. If it won't, or the router is behind another one, a helper the owner chose passes sealed bytes along
//! instead. Either way the caller comes in by a door of its own, where everybody has to show an invitation.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::{my_address, now},
    disk,
    line::Place,
    share::Site,
    shelf::Shelf,
};
use ferry_core::Print;
use serde_json::{Value, json};
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

mod called;
pub(crate) mod helper;
mod now;
mod router;

use now::Now;

/// What the owner chose, for each shelf. A helper's link has a secret in it, so this is never in the index.
const FILE: &str = "outside.json";
/// The last thing that was found out, in the index.
const NOW: &str = "outside";
const PORT: &str = "outside_port";
/// How often to see whether the owner changed their mind.
const OFTEN: Duration = Duration::from_secs(2);
/// How often to ask the router again. It may have been restarted, or have a new address.
const AGAIN: Duration = Duration::from_secs(600);
/// How long what we found out stays true if nobody says it again. Whoever was sharing may have been stopped.
const STALE: u64 = 60;

pub(crate) const OUTSIDE: Action = Action {
    name: "outside",
    says: "Let people you've invited reach this shelf from another home. It asks your router, or uses a helper you choose",
    needs: &[
        may(
            "helper",
            Kind::Text,
            "The link from `ferry helper`, if your router can't do it. It sees your address and theirs, never your comics",
        ),
        may("router", Kind::Yes, "Forget the helper, and ask your router again"),
        may("off", Kind::Yes, "Only your own network"),
    ],
    does: Does::Keys,
    run: outside,
};

/// What the owner chose.
#[derive(Clone, PartialEq)]
struct Choice {
    helper: Option<Place>,
    /// Keeps this shelf's place at a helper, and says nothing about whose it is.
    place: Print,
}
fn rows(home: &Path) -> R<Vec<Value>> {
    disk::saved(&home.join(FILE), "list of shelves other homes can reach", |row| {
        row["shelf"].is_string() && row["place"].as_str().and_then(Print::read).is_some() && row["on"].is_boolean()
    })
}
fn choice(shelf: &Shelf, home: &Path) -> R<Option<Choice>> {
    let Some(row) = rows(home)?.into_iter().find(|row| row["shelf"] == shelf.folder() && row["on"] == true) else {
        return Ok(None);
    };
    let helper = row["helper"].as_str().map(helper::read).transpose()?;
    Ok(Some(Choice { helper, place: row["place"].as_str().and_then(Print::read).ok_or("that isn't a place")? }))
}
/// Whether the owner turned it on for this shelf.
pub(crate) fn on(shelf: &Shelf, home: &Path) -> R<bool> {
    Ok(choice(shelf, home)?.is_some())
}
fn outside(a: &Asked) -> R<Answer> {
    let (shelf, off) = (a.shelf()?, a.yes("off"));
    if !off {
        disk::sharing(a.home)?;
    }
    let link = a.text("helper").map(str::trim);
    if let Some(link) = link {
        helper::read(link)?;
    }
    {
        let _turn = disk::turn(a.home, FILE)?;
        let mut all = rows(a.home)?;
        let old = all.iter().position(|row| row["shelf"] == shelf.folder()).map(|at| all.remove(at));
        let mut row = old.map_or_else(
            || random().map(|place| json!({ "shelf": shelf.folder(), "place": Print::from_bytes(place).to_string() })),
            Ok,
        )?;
        row["on"] = json!(!off);
        if let Some(link) = link {
            row["helper"] = json!(link);
        } else if a.yes("router") {
            row["helper"] = Value::Null;
        }
        all.push(row);
        disk::secret(&a.home.join(FILE), &serde_json::to_vec_pretty(&all)?)?;
    }
    // What was true before isn't any more. Whoever is sharing says the next thing.
    let sharing = crate::devices::door(&shelf)?.is_some();
    said(&shelf, if sharing { Now::Looking } else { Now::Idle }, None)?;
    let (data, text) = told(&shelf, a.home)?;
    Ok(Answer::new(data, text))
}
fn said(shelf: &Shelf, what: Now, at: Option<&str>) -> R<()> {
    shelf.set(NOW, &json!({ "now": what.name(), "address": at, "at": now() }).to_string())
}
fn state(shelf: &Shelf, home: &Path) -> R<(Now, Option<String>)> {
    if !on(shelf, home)? {
        return Ok((Now::Off, None));
    }
    let last: Value = shelf.own(NOW)?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
    let found = Now::ALL.into_iter().find(|n| last["now"] == n.name());
    let fresh = last["at"].as_u64().is_some_and(|at| now().abs_diff(at) <= STALE);
    Ok(match found.filter(|_| fresh) {
        Some(what) => (what, last["address"].as_str().filter(|_| what.open()).map(String::from)),
        None => (Now::Idle, None),
    })
}
/// For whoever asks about guests, in both forms.
pub(crate) fn told(shelf: &Shelf, home: &Path) -> R<(Value, String)> {
    let (what, at) = state(shelf, home)?;
    let helper = choice(shelf, home)?.is_some_and(|c| c.helper.is_some());
    let (says, next) = what.says();
    let data = json!({
        "on": what != Now::Off, "open": what.open(), "now": what.name(), "helper": helper, "address": at, "says": says, "next": next
    });
    Ok((data, if next.is_empty() { format!("{says}.") } else { format!("{says}. {next}") }))
}
/// Where somebody in another home finds this shelf. Nothing if it's off, and an error if it's on and they couldn't.
pub(crate) fn address(shelf: &Shelf, home: &Path) -> R<Option<String>> {
    match state(shelf, home)? {
        (Now::Off, _) => Ok(None),
        (_, Some(at)) => Ok(Some(at)),
        (what, None) => {
            let (says, next) = what.says();
            Err(format!("{says}. {next}. To invite someone on your own network, `ferry outside --off FOLDER` first")
                .into())
        }
    }
}

fn random() -> R<[u8; 32]> {
    let mut some = [0; 32];
    getrandom::fill(&mut some).map_err(|_| "couldn't make a secret")?;
    Ok(some)
}
/// Something to count somebody by that could never be an address here. Nothing from outside is counted by an address it
/// claims, or is ever taken for this computer.
pub(crate) fn stand_in(what: &[u8]) -> IpAddr {
    let mut ip = [0; 16];
    ip.iter_mut().zip([0xfd].iter().chain(Print::of(what).as_bytes())).for_each(|(to, from)| *to = *from);
    Ipv6Addr::from(ip).into()
}

/// A listener on a thread, until it's dropped.
struct Door {
    port: u16,
    on: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Door {
    fn open(port: u16, each: impl Fn(TcpStream, IpAddr) + Send + 'static) -> R<Door> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))?;
        let (port, on) = (listener.local_addr()?.port(), Arc::new(AtomicBool::new(true)));
        let open = on.clone();
        let thread = thread::spawn(move || {
            while open.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((s, who)) if open.load(Ordering::Acquire) => each(s, who.ip()),
                    Ok(_) => break,
                    Err(_) => thread::sleep(Duration::from_millis(50)),
                }
            }
        });
        Ok(Door { port, on, thread: Some(thread) })
    }
}
impl Drop for Door {
    /// It's waiting for somebody, so somebody has to knock before it notices. Then the port is free for the next one.
    fn drop(&mut self) {
        self.on.store(false, Ordering::Release);
        let heard = TcpStream::connect_timeout(&([127, 0, 0, 1], self.port).into(), Duration::from_millis(200));
        if let (Ok(_), Some(thread)) = (heard, self.thread.take()) {
            let _ = thread.join();
        }
    }
}

/// What's open now, and what closes it when it's dropped.
enum Route {
    Router { way: Option<(router::Way, Door)>, now: Now, me: Option<Ipv4Addr>, asked: Instant },
    Helper(called::Kept),
}
impl Route {
    fn now(&self) -> (Now, Option<String>) {
        match self {
            Route::Router { way, now, .. } => (*now, way.as_ref().map(|(way, _)| way.at())),
            Route::Helper(kept) => kept.now(),
        }
    }
}
impl Drop for Route {
    fn drop(&mut self) {
        if let Route::Router { way: Some((way, _)), .. } = self {
            way.close();
        }
    }
}
fn here() -> Option<Ipv4Addr> {
    my_address()?.parse().ok()
}
/// Asks the router for a way in, at the port it was at last time so a link that was sent still works.
fn by_router(site: &Arc<Site>, me: Option<Ipv4Addr>) -> R<Route> {
    let last = site.with(|s| s.own(PORT))?.and_then(|p| p.parse().ok()).unwrap_or(0);
    let to = Arc::downgrade(site);
    let each = move |s, who: IpAddr| {
        if let Some(site) = to.upgrade() {
            site.let_in(s, stand_in(who.to_string().as_bytes()), true);
        }
    };
    let asked = Instant::now();
    let door = Door::open(last, each.clone()).or_else(|_| Door::open(0, each))?;
    let want = if last == 0 { door.port } else { last };
    let found = me.ok_or(Now::Shut).and_then(|me| router::Router::near(me).open(door.port, want));
    Ok(match found {
        Ok(way) => {
            site.with(|s| s.set(PORT, &way.port.to_string()))?;
            Route::Router { way: Some((way, door)), now: Now::Router, me, asked }
        }
        Err(now) => Route::Router { way: None, now, me, asked },
    })
}
/// Keeps a way in open for as long as this door is, and the owner wants one.
pub(crate) fn start(site: &Arc<Site>) {
    let site: Weak<Site> = Arc::downgrade(site);
    thread::spawn(move || {
        let mut open: Option<(Choice, Route)> = None;
        while let Some(site) = site.upgrade().filter(|site| site.pass.lets_in()) {
            if let Err(e) = look(&site, &mut open) {
                eprintln!("ferry: {e}");
            }
            drop(site);
            thread::sleep(OFTEN);
        }
    });
}
fn look(site: &Arc<Site>, open: &mut Option<(Choice, Route)>) -> R<()> {
    let may = !site.desk.leaving() && disk::sharing(&site.home).is_ok();
    let wanted = if may { site.with(|s| choice(s, &site.home))? } else { None };
    let Some(wanted) = wanted else {
        *open = None;
        return Ok(());
    };
    if open.as_ref().is_some_and(|(was, _)| *was != wanted) {
        *open = None;
    }
    match open {
        Some((_, Route::Helper(_))) => {}
        Some((_, Route::Router { way: Some((way, door)), now, me, asked })) if here() == *me => {
            if asked.elapsed() >= AGAIN {
                *asked = Instant::now();
                match me.ok_or(Now::Shut).and_then(|me| router::Router::near(me).open(door.port, way.port)) {
                    Ok(new) => *way = new,
                    // Whoever's inside stays. It's asked again in a moment, from the start.
                    Err(why) => (*now, *me) = (why, None),
                }
            }
        }
        Some((_, Route::Router { way: None, me, asked, .. })) if here() == *me && asked.elapsed() < AGAIN => {}
        _ => {
            site.with(|s| said(s, Now::Looking, None))?;
            // What was open is closed first, so its port is free.
            *open = None;
            let route = match &wanted.helper {
                Some(helper) => Route::Helper(called::Kept::start(Arc::downgrade(site), helper.clone(), wanted.place)),
                None => by_router(site, here())?,
            };
            *open = Some((wanted, route));
        }
    }
    let Some((_, route)) = open else { return Ok(()) };
    let (what, at) = route.now();
    site.with(|s| said(s, what, at.as_deref()))
}
