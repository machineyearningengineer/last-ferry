//! Fetching a chapter from everybody who has some of it. Who to ask for what is decided in [`ferry_core::crowd`], so here
//! there are only the lines, the clock and the disk.
use crate::{
    R,
    coming::{self, Note},
    copy::{Copier, Done},
    line::{Fill, Line, Place, Stop},
    page::{self, Lie, Piece, local},
    part::Part,
    shelf::same,
};
use ferry_core::{
    Crowd, Fault, Have, Print,
    crowd::{EACH, HANDS, Next, Went},
    format::Release,
};
use std::{
    collections::HashSet,
    fmt,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

mod look;

/// How often everybody is asked again what they have. Somebody who's still copying has more each time.
const LOOK: Duration = Duration::from_secs(2);
/// How long somebody gets before we look for somebody quicker.
const CHANCE: Duration = Duration::from_secs(1);

/// Whoever this chapter was coming from can't be reached, and nobody else has it.
#[derive(Debug)]
pub(crate) struct Dark(String);
impl fmt::Display for Dark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Dark {}

/// Somebody who might have it.
struct Ferry {
    at: Place,
    /// Lines that are open with nothing on them. Whoever needs one next takes it, because a full ferry may not let us in
    /// again.
    lines: Vec<Line>,
    /// Whether somebody is asking them what they have.
    asking: bool,
    /// When we asked them last, provided they answered that they still have every page.
    answered: Option<Instant>,
}
impl Ferry {
    fn line(&mut self) -> Line {
        self.lines.pop().unwrap_or_else(|| Line::new(self.at.clone()))
    }
    fn keep(&mut self, line: Line) {
        if line.ready() {
            self.lines.push(line);
        }
    }
}
struct State {
    /// Idle lines from the previous chapter's first ferry, for this copy alone.
    previous: Vec<Line>,
    crowd: Crowd,
    /// In the order they joined the crowd. The first is who the link came from.
    ferries: Vec<Ferry>,
    looked: Option<Instant>,
    /// The first thing that went wrong, and with whom. The one worth hearing is from the ferry you chose.
    why: Option<(usize, String)>,
    dark: bool,
    /// Give a busy page the full wait on its second line, even if small questions get through.
    retried: Have,
}
struct Sources {
    release: Print,
    /// The same pages, signed by other people. Whoever has one of those can send them too.
    twins: Vec<Print>,
    pages: usize,
    began: Instant,
    state: Mutex<State>,
    moved: Condvar,
}
/// Millionths of a second for each kilobyte.
fn pace(took: Duration, bytes: u64) -> u64 {
    u64::try_from(took.as_micros()).unwrap_or(u64::MAX) / (bytes / 1024 + 1) + 1
}
impl Sources {
    fn new((release, twins): (Print, Vec<Print>), here: Have, pages: usize, previous: Vec<Line>) -> Arc<Sources> {
        let dice = getrandom::u64().unwrap_or(0);
        let (crowd, retried) = (Crowd::new(pages, here, dice), Have::none(pages));
        let state =
            Mutex::new(State { previous, crowd, ferries: vec![], looked: None, why: None, dark: false, retried });
        Arc::new(Sources { release, twins, pages, began: Instant::now(), state, moved: Condvar::new() })
    }
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn now(&self) -> u64 {
        u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
    fn next(&self, reading: Option<usize>) -> (Next, Option<Line>) {
        let (now, mut state) = (self.now(), self.state());
        let next = state.crowd.next(now, reading);
        let mut line = |who: usize| state.ferries.get_mut(who).map(Ferry::line);
        (next, if let Next::Ask { who, .. } = next { line(who) } else { None })
    }
    fn went(&self, page: usize, (who, line): (usize, Line), went: Went, why: Option<String>) {
        let (now, mut state) = (self.now(), self.state());
        let full = went == Went::Full;
        state.crowd.went(now, page, who, went);
        // They were full all this time, so don't wait as long again for each of their other chapters.
        state.dark |= full && who == 0 && state.crowd.over(who);
        if let Some(f) = state.ferries.get_mut(who) {
            f.keep(line);
        }
        if let Some(why) = why {
            state.blame(who, &why);
        }
        drop(state);
        self.moved.notify_all();
    }
    fn stuck(&self) -> Box<dyn std::error::Error + Send + Sync> {
        let state = self.state();
        let why = state.why.as_ref().map_or("nobody who might have it can be reached", |(_, why)| why);
        if state.dark { Dark(why.into()).into() } else { why.into() }
    }
}
impl State {
    fn blame(&mut self, who: usize, why: &str) {
        if self.why.as_ref().is_none_or(|(before, _)| who < *before) {
            self.why = Some((who, why.into()));
        }
    }
}

/// A page on its way, and whoever is sending it. If somebody free would be much quicker, they get to send the rest.
struct Watched<'a> {
    part: &'a mut Part,
    all: &'a Sources,
    page: usize,
    who: usize,
    began: Instant,
    looked: Instant,
    /// How many bytes this one has sent.
    sent: u64,
}
impl Watched<'_> {
    fn check(&mut self) -> R<()> {
        if self.looked.elapsed() > CHANCE {
            self.looked = Instant::now();
            if self.all.state().crowd.better(self.all.now(), self.page, self.who, self.pace()) {
                return Err(Stop::Slow.into());
            }
        }
        Ok(())
    }

    fn pace(&self) -> u64 {
        pace(self.began.elapsed(), self.sent)
    }
}
/// A full disk is nobody else's fault, so it stops everything.
fn ours<T>(done: R<T>) -> R<T> {
    done.map_err(|e| if e.is::<Stop>() { e } else { Stop::Disk(e.to_string()).into() })
}
impl Fill for Watched<'_> {
    fn size(&self) -> u64 {
        self.part.size()
    }
    fn empty(&mut self) -> R<()> {
        ours(self.part.empty())
    }
    fn add(&mut self, some: &[u8]) -> R<()> {
        ours(self.part.add(some))?;
        self.sent += some.len() as u64;
        self.check()
    }
    /// Is it still worth waiting for them?
    fn wait(&mut self, unanswered: Option<Instant>) -> R<()> {
        // A later answer on another line can justify asking again once. After the first byte
        // only a quicker ferry can take over early. The same one might refuse a range request.
        if let Some(asked) = unanswered.filter(|t| t.elapsed() >= LOOK + CHANCE) {
            let mut state = self.all.state();
            if !state.retried.has(self.page)
                && state.ferries.get(self.who).and_then(|f| f.answered).is_some_and(|later| later > asked)
            {
                state.retried.add(self.page);
                return Err(Stop::Slow.into());
            }
        }
        self.check()
    }
}
impl Piece for Watched<'_> {
    fn bytes(&self) -> R<Vec<u8>> {
        ours(self.part.bytes())
    }
}

/// How it's going, all hands together.
struct Told {
    /// False means somebody paused it.
    well: R<bool>,
    fetched: u64,
}
impl Copier<'_> {
    /// Fetches every page of a chapter that anybody has. False means somebody paused it.
    pub(crate) fn gather(&self, note: &Note, list: &Release, done: &mut Done, lines: &mut Vec<Line>) -> R<bool> {
        let (root, pages) = (&self.shelf.root, &list.files);
        let (mut here, mut seen) = (Have::none(pages.len()), HashSet::new());
        for (n, p) in pages.iter().enumerate() {
            if note.stopped(root) {
                return Ok(false);
            }
            if !seen.insert(p.print) || coming::waiting(root, &p.print) {
                here.add(n);
            } else if let Some(b) = local(self.shelf, &p.print) {
                Part::open(root, note, &p.print)?.finish(Some(&b))?;
                done.reused += p.bytes;
                here.add(n);
            }
        }
        let twins = self.shelf.twins(&same(pages.iter().map(|p| p.print)))?;
        let all = Sources::new((note.release, twins), here, pages.len(), std::mem::take(lines));
        let told = Mutex::new(Told { well: Ok(true), fetched: 0 });
        let told = || told.lock().unwrap_or_else(PoisonError::into_inner);
        thread::scope(|s| {
            for _ in 0..HANDS.min(pages.len()) {
                let (all, told, home) = (&all, &told, self.home);
                s.spawn(move || {
                    while matches!(told().well, Ok(true)) {
                        if note.stopped(root) {
                            told().well = Ok(false);
                            break;
                        }
                        // Read again each time, so somebody you add while it's arriving helps straight away.
                        if let Err(e) = all.look(home, note) {
                            told().well = Err(e);
                            break;
                        }
                        let (n, who, mut line) = match all.next(note.reading(root)) {
                            (Next::Ask { page, who }, Some(line)) => (page, who, line),
                            (Next::Ask { .. }, None) => break,
                            (Next::Wait, _) => {
                                drop(all.moved.wait_timeout(all.state(), Duration::from_millis(100)));
                                continue;
                            }
                            (Next::Done, _) => break,
                            (Next::Stuck, _) => {
                                told().well = Err(all.stuck());
                                break;
                            }
                        };
                        let Some(p) = pages.get(n) else { break };
                        let mut one = || -> R<(Went, Option<String>)> {
                            let mut part = Part::open(root, note, &p.print)?;
                            let now = Instant::now();
                            let mut to =
                                Watched { part: &mut part, all, page: n, who, began: now, looked: now, sent: 0 };
                            line.idle = note.idle(root);
                            let sent = page::one(&mut line, p, &mut to);
                            let (pace, some) = (to.pace(), to.sent > 0);
                            let Err(e) = sent else {
                                part.finish(None)?;
                                return Ok((Went::Sent(pace), None));
                            };
                            let why = Some(format!("page {}: {e}", n + 1));
                            Ok(match e.downcast_ref::<Stop>() {
                                Some(Stop::Slow) => (Went::Part(pace), None),
                                Some(Stop::Missing) => (Went::Missing, why),
                                Some(Stop::Full) => (Went::Full, why),
                                Some(Stop::Later) => {
                                    // They'd say the same for the next chapter.
                                    all.state().dark |= who == 0;
                                    (Went::Away, Some(e.to_string()))
                                }
                                Some(Stop::Held | Stop::Disk(_)) => return Err(e),
                                None if e.is::<Lie>() => return Err(e),
                                None if matches!(e.downcast_ref(), Some(Fault::Changed | Fault::TooBig)) => {
                                    (Went::Changed, why)
                                }
                                None if !line.answers() => (Went::Away, why),
                                None | Some(Stop::Quiet) if some => (Went::Part(pace), why),
                                None | Some(Stop::Quiet) => (Went::Nothing, why),
                            })
                        };
                        let got = one();
                        let (how, why) = got.as_ref().map_or((Went::Spared, None), Clone::clone);
                        all.went(n, (who, line), how, why);
                        let mut told = told();
                        match got {
                            Ok((Went::Sent(_), _)) => told.fetched += p.bytes,
                            Err(e) if told.well.is_ok() => {
                                told.well =
                                    if matches!(e.downcast_ref(), Some(Stop::Held)) { Ok(false) } else { Err(e) };
                            }
                            _ => {}
                        }
                    }
                });
            }
        });
        // All page workers have finished. A late availability answer stays with the old chapter.
        let mut told = told();
        // Keep lines for chapters that fit in one round. On long transfers a line may have
        // reconnected mid-page, and carrying it over can cost more bytes on a lossy link.
        let mut state = all.state();
        if seen.len() <= EACH
            && matches!(told.well, Ok(true))
            && !state.crowd.over(0)
            && let Some(f) = state.ferries.first_mut()
        {
            f.lines.truncate(EACH);
            *lines = std::mem::take(&mut f.lines);
        }
        done.fetched += told.fetched;
        std::mem::replace(&mut told.well, Ok(true))
    }
}
