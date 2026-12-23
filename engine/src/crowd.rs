//! Everybody who has a chapter, and which of its pages to ask each of them for. All of them are used at once, and
//! whoever is quickest ends up sending the most. It doesn't matter who a page came from, because its fingerprint does
//! the proving.
use crate::{
    R,
    coming::{self, Note, Part},
    copy::{Copier, Done, link},
    known,
    line::{Held, Line},
    page::{Lie, People, local},
};
use ferry_core::{Have, Print, format::Release, http::Thing};
use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

/// How many pages one ferry is asked for at once, and how many arrive at once from all of them.
const EACH: usize = 4;
const HANDS: usize = 8;
/// How often everybody is asked again what they have. Somebody who's still copying has more each time.
const LOOK: Duration = Duration::from_secs(5);
/// After this many broken promises, somebody isn't asked first again for this chapter.
const STRIKES: u32 = 3;

struct Ferry {
    host: String,
    /// What they said they have. Nothing, if they didn't say or let us down.
    have: Option<Have>,
    asking: bool,
    busy: usize,
    /// Millionths of a second for each kilobyte, lately.
    pace: Option<u64>,
    strikes: u32,
}
struct State {
    /// Pages that are here, or that somebody has been asked for.
    asked: Have,
    ferries: Vec<Ferry>,
    looked: Option<Instant>,
}
/// Who has one chapter.
struct Crowd {
    release: Print,
    pages: usize,
    state: Mutex<State>,
    moved: Condvar,
}
/// How asking somebody went.
enum Went {
    Sent(Duration),
    Failed,
    /// They weren't needed after all.
    Spared,
}
enum Next {
    Ask(usize, String),
    /// Everybody who's worth asking is busy.
    Wait,
    Done,
}

fn whole(pages: usize) -> Have {
    let mut all = Have::none(pages);
    (0..pages).for_each(|n| all.add(n));
    all
}
impl Crowd {
    fn new(release: Print, asked: Have, pages: usize) -> Arc<Crowd> {
        let state = Mutex::new(State { asked, ferries: vec![], looked: None });
        Arc::new(Crowd { release, pages, state, moved: Condvar::new() })
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Asks everybody what they have, now and then. The first is who the link came from. A dock of plain files can't
    /// answer, so they're believed until they let us down. Nobody waits for the answers.
    fn look(self: &Arc<Crowd>, hosts: impl FnOnce() -> Vec<String>) {
        if self.state().looked.is_some_and(|at| at.elapsed() < LOOK) {
            return;
        }
        let hosts = hosts();
        let mut state = self.state();
        state.looked = Some(Instant::now());
        for (n, host) in hosts.into_iter().enumerate() {
            let at = state.ferries.iter().position(|f| f.host == host).unwrap_or(state.ferries.len());
            if at == state.ferries.len() {
                let have = (n == 0).then(|| whole(self.pages));
                state.ferries.push(Ferry { host: host.clone(), have, asking: false, busy: 0, pace: None, strikes: 0 });
            }
            let Some(ferry) = state.ferries.get_mut(at).filter(|f| !f.asking && f.strikes < STRIKES) else { continue };
            ferry.asking = true;
            let crowd = Arc::clone(self);
            thread::spawn(move || {
                let said = Line::new(&host).get(Thing::Have(crowd.release), crowd.pages.div_ceil(8) as u64);
                let said = said.ok().and_then(|bits| Have::read(&bits, crowd.pages));
                let said = said.or_else(|| (n == 0).then(|| whole(crowd.pages)));
                if let Some(ferry) = crowd.state().ferries.get_mut(at) {
                    (ferry.asking, ferry.have) = (false, said);
                }
                crowd.moved.notify_all();
            });
        }
    }
    /// The next page in reading order, and who would get it here soonest. Somebody slow is only asked if waiting for
    /// somebody quick would take even longer.
    fn next(&self, reading: usize) -> Next {
        let mut state = self.state();
        let State { asked, ferries, .. } = &mut *state;
        let guess = ferries.iter().filter_map(|f| f.pace).min().unwrap_or(1);
        let soonest = |n: usize, ferries: &mut Vec<Ferry>| {
            let has = ferries.iter_mut().filter(|f| f.have.as_ref().is_some_and(|h| h.has(n)));
            has.min_by_key(|f| (f.pace.unwrap_or(guess).saturating_mul(f.busy as u64 + 1), f.busy)).map(|f| {
                (f.busy < EACH).then(|| {
                    f.busy += 1;
                    f.host.clone()
                })
            })
        };
        let mut left = (reading..self.pages).chain(0..reading.min(self.pages)).filter(|n| !asked.has(*n)).peekable();
        let Some(&first) = left.peek() else { return Next::Done };
        let mut nobody = true;
        let found = left.find_map(|n| {
            let who = soonest(n, ferries);
            nobody &= who.is_none();
            Some((n, who??))
        });
        // Nobody says they have any of it, so ask around. Somebody who isn't sure may still have it.
        let hope = || (nobody && ferries.iter().all(|f| f.busy == 0)).then(|| (first, String::new()));
        let Some((n, who)) = found.or_else(hope) else { return Next::Wait };
        asked.add(n);
        Next::Ask(n, who)
    }
    fn back(&self, who: &str, bytes: u64, went: Went) {
        if let Some(f) = self.state().ferries.iter_mut().find(|f| f.host == who) {
            f.busy = f.busy.saturating_sub(1);
            if let Went::Sent(took) = went {
                let pace = u64::try_from(took.as_micros()).unwrap_or(u64::MAX) / (bytes / 1024 + 1) + 1;
                f.pace = Some(f.pace.map_or(pace, |old| old.midpoint(pace)));
            } else if matches!(went, Went::Failed) {
                (f.have, f.strikes) = (None, f.strikes + 1);
            }
        }
        self.moved.notify_all();
    }
    fn wait(&self) {
        drop(self.moved.wait_timeout(self.state(), Duration::from_millis(100)));
    }
}

/// How it's going, all hands together.
struct Told {
    /// False means somebody paused it.
    well: R<bool>,
    fetched: u64,
    reused: u64,
}
impl Copier<'_> {
    /// Fetches every page of a chapter, the one being read first. False means somebody paused it.
    pub(crate) fn gather(&self, note: &Note, list: &Release, done: &mut Done) -> R<bool> {
        let (root, pages) = (&self.shelf.root, &list.pages);
        let (mut asked, mut seen) = (Have::none(pages.len()), HashSet::new());
        for (n, p) in pages.iter().enumerate() {
            if !seen.insert(p.print) || coming::waiting(root, &p.print) {
                asked.add(n);
            }
        }
        let crowd = Crowd::new(note.release, asked, pages.len());
        let told = Mutex::new(Told { well: Ok(true), fetched: 0, reused: 0 });
        let told = || told.lock().unwrap_or_else(PoisonError::into_inner);
        thread::scope(|s| -> R<()> {
            for _ in 0..HANDS.min(pages.len()) {
                let mine = self.shelf.again(self.home)?;
                let (crowd, told, home) = (&crowd, &told, self.home);
                s.spawn(move || {
                    let mut people = People::new([]);
                    while matches!(told().well, Ok(true)) {
                        if note.held(root) {
                            told().well = Ok(false);
                            break;
                        }
                        crowd.look(|| hosts(home, &note.from));
                        let (n, who) = match crowd.next(note.reading(root).unwrap_or(0)) {
                            Next::Ask(n, who) => (n, who),
                            Next::Wait => {
                                crowd.wait();
                                continue;
                            }
                            Next::Done => break,
                        };
                        let Some(p) = pages.get(n) else { break };
                        let (began, mut went) = (Instant::now(), Went::Spared);
                        let mut one = || -> R<bool> {
                            let mut part = Part::open(root, note, &p.print)?;
                            let here = local(&mine, &p.print);
                            if here.is_none() {
                                hosts(home, &note.from).iter().for_each(|h| people.join(h));
                                let sent = people.fetch(&who, p, &mut part);
                                went = match &sent {
                                    Ok((_, true)) => Went::Sent(began.elapsed()),
                                    Err(e) if e.is::<Held>() => Went::Spared,
                                    _ => Went::Failed,
                                };
                                sent?;
                            }
                            part.finish(here.as_deref())?;
                            Ok(here.is_some())
                        };
                        let got = one();
                        crowd.back(&who, p.bytes, went);
                        let mut told = told();
                        match got {
                            Ok(true) => told.reused += p.bytes,
                            Ok(false) => told.fetched += p.bytes,
                            Err(_) if told.well.is_err() => {}
                            Err(e) if e.is::<Held>() => told.well = Ok(false),
                            Err(e) if e.is::<Lie>() => told.well = Err(e),
                            Err(e) => told.well = Err(format!("{}, page {}: {e}", note.title, n + 1).into()),
                        }
                    }
                });
            }
            Ok(())
        })?;
        let mut told = told();
        done.fetched += told.fetched;
        done.reused += told.reused;
        std::mem::replace(&mut told.well, Ok(true))
    }
}
/// Who the link came from, then everybody else whose shelf you've copied. It's read again each time, so somebody you
/// add while it's arriving helps straight away.
fn hosts(home: &Path, from: &str) -> Vec<String> {
    let others = known::all(home).into_iter().filter(|l| l != from);
    std::iter::once(from.to_string()).chain(others).filter_map(|l| Some(link(&l).ok()?.0)).collect()
}
