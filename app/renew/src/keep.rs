//! What the helper does once the app has closed: changes the two over, opens the new one, and watches it start.
use crate::{
    Lock, R,
    line::{Line, Word, say},
    place::{Place, whole},
};
use ferry_renewal::{Channel, Journal, Phase, Step};
use std::{
    ffi::{OsStr, OsString},
    io::{Read, stdin},
    os::unix::process::{CommandExt, ExitStatusExt},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

/// An app that's closing has let go of the helper a moment before it's gone.
const CLOSING: Duration = Duration::from_secs(5);

/// How to open the app, and how patient to be.
#[derive(Clone, Debug)]
pub struct Opening {
    /// The program inside the app, such as `Contents/MacOS/Ferry`.
    pub program: PathBuf,
    /// The one you chose. Without it nothing new goes in, but the old one can still come back.
    pub channel: Option<Channel>,
    /// What it's told. The same as the one that closed was.
    pub args: Vec<OsString>,
    /// How long it may take to show a window.
    pub patience: Duration,
    /// How long it has to stay open after that.
    pub settle: Duration,
}
/// How one start went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    Works,
    /// Somebody quit it, or turned the Mac off, before it was ready. That says nothing about the app.
    Left,
    Fails,
}

/// What the helper leaves to whoever runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// A window has just opened. Started by a helper, it may be behind others.
    Front,
    /// The new one doesn't start, and the old one is damaged.
    Stuck,
}
/// Whether the app is open, apart from in whoever asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Others {
    Open,
    Closed,
    /// The system wouldn't say. Then nothing may move, but Ferry may still be opened.
    Unsure,
}
/// The helper, told `APP PROGRAM CHANNEL [ARGUMENTS]`. It waits for whoever started it to close, which closes this
/// program's input, and carries the update on.
pub fn help(mut told: impl Iterator<Item = OsString>, show: &mut dyn FnMut(&OsStr, Show)) -> R<()> {
    let (Some(app), Some(program), Some(channel)) = (told.next(), told.next(), told.next()) else {
        return Err("Ferry starts this by itself when it restarts into a new version".into());
    };
    let place = Place::new(Path::new(&app))?;
    // The first start of a new version may rebuild its index, and the screens themselves give up on that after a minute.
    let [patience, settle] = [120, 10].map(Duration::from_secs);
    let channel = channel.to_str().and_then(Channel::read);
    let opening = Opening { program: program.into(), channel, args: told.collect(), patience, settle };
    // The app holds the other end, and the system closes it however the app ends.
    let (gone, went) = mpsc::channel();
    thread::spawn(move || {
        drop(stdin().read_to_end(&mut vec![]));
        gone.send(()).ok();
    });
    if went.recv_timeout(Duration::from_secs(60)).is_err() {
        return Ok(()); // it's still open, so nothing may move
    }
    let Some(held) = place.lock(Duration::from_secs(10)) else { return Ok(()) };
    place.keep(held, &opening, &mut |step| match step {
        "Front" => show(&app, Show::Front),
        "Stuck" => show(&app, Show::Stuck),
        _ => {}
    })
}

/// An app that was just opened.
struct Opened {
    app: Child,
    line: Line,
}
impl Opened {
    /// Nothing, while it's open.
    fn ended(&mut self) -> Option<ExitStatus> {
        self.app.try_wait().ok().flatten()
    }
}

impl Place {
    /// Carries an update on from wherever it was, until an app that starts is open. Nobody else may be doing the same.
    /// `step` hears what's about to happen. Two of those are for whoever called: `Front`, when a window has just opened and
    /// may be behind others, and `Stuck`, when neither app is any good.
    pub fn keep(&self, held: Lock, opening: &Opening, step: &mut dyn FnMut(&str)) -> R<()> {
        if let Some(journal) = self.read()
            && self.carry_on(journal, opening, step)?
        {
            return Ok(());
        }
        // Somebody was quicker and opened it by hand. Two of them would be writing to the same things.
        if self.others(&opening.program) == Others::Open {
            return Ok(());
        }
        let mut now = self.open(opening)?;
        // If the old one couldn't come back, this is the one that fails. It mustn't ask for a helper again while this one
        // is still here, or the two would take turns for ever.
        let until = Instant::now() + opening.patience;
        let mut wait = |enough: fn(&Line) -> bool| {
            while !enough(&now.line) && now.ended().is_none() && Instant::now() < until {
                now.line.listen();
            }
            enough(&now.line) && now.ended().is_none()
        };
        wait(|line| line.begun);
        // From here it may want to write something down itself.
        drop(held);
        if wait(|line| line.ready) {
            step("Front");
        }
        Ok(())
    }
    /// True, if there's nothing left to open.
    fn carry_on(&self, mut journal: Journal, opening: &Opening, step: &mut dyn FnMut(&str)) -> R<bool> {
        loop {
            let [at, beside] = self.seals().map(|seal| seal.map(|seal| seal.print));
            let next = journal.next(at.as_deref(), beside.as_deref());
            step(&format!("{next:?}"));
            let back = journal.phase == Phase::Returning;
            match next {
                // Everything was checked when it arrived. It has been lying there since, where others can reach it.
                Step::Begin | Step::Exchange
                    if !back && !(self.may_go_in(&journal, opening.channel) && whole(&self.beside())) =>
                {
                    // On a full disk it stays where it is, and is found out again next time.
                    drop(self.throw_away());
                    return Ok(false);
                }
                // The new one doesn't start and the old one is no longer what it was. Nobody can choose between them but you.
                Step::Exchange if back && !(self.may_come_back(&journal) && whole(&self.beside())) => {
                    journal.took(Step::Forget);
                    drop(self.write(&journal));
                    step("Stuck");
                    return Ok(true);
                }
                // A second copy of Ferry was opened, and this would change the app it's running from. What's written down
                // stays as it is, for when that one has closed.
                Step::Begin | Step::Exchange | Step::Try if self.others(&opening.program) == Others::Open => {
                    return Ok(true);
                }
                Step::Begin | Step::Exchange if self.others(&opening.program) != Others::Closed => return Ok(false),
                // Until now nothing has moved, so a full disk only means no update today.
                Step::Begin => {
                    journal.took(next);
                    if self.write(&journal).is_err() {
                        return Ok(false);
                    }
                }
                Step::Exchange => {
                    if self.exchange().is_err() {
                        return Ok(false);
                    }
                    step("Exchanged");
                    journal.took(next);
                    // If this can't be written, what's where says the same.
                    drop(self.write(&journal));
                }
                Step::Try => {
                    journal.took(next);
                    drop(self.write(&journal));
                    step("Opening");
                    match self.watch(opening, step) {
                        Start::Works => {
                            self.settle();
                            journal.started();
                        }
                        Start::Left => journal.quit(),
                        Start::Fails => continue,
                    }
                    return self.write(&journal).map(|()| true);
                }
                // Written first, so a version that doesn't start isn't offered again even if this is where the power goes.
                Step::GoBack => {
                    self.give_up();
                    journal.took(next);
                    drop(self.write(&journal));
                }
                Step::Returned => {
                    journal.took(next);
                    drop(self.write(&journal));
                }
                Step::Rest | Step::Forget => return Ok(false),
            }
        }
    }
    /// Whether anybody has this app open, once one that's closing has had time to.
    fn others(&self, program: &Path) -> Others {
        let until = Instant::now() + CLOSING;
        loop {
            let now = match self.open_elsewhere(program) {
                Ok(false) => return Others::Closed,
                Ok(true) => Others::Open,
                Err(_) => Others::Unsure,
            };
            if Instant::now() >= until {
                return now;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    /// Opens whatever is in place. The app gets everything this program was given, such as where home is, and a group of
    /// its own.
    fn open(&self, opening: &Opening) -> R<Opened> {
        let (line, end) = Line::new()?;
        let mut app = Command::new(self.app.join(&opening.program));
        app.args(&opening.args).stdin(end).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
        Ok(Opened { app: app.spawn()?, line })
    }
    fn watch(&self, opening: &Opening, step: &mut dyn FnMut(&str)) -> Start {
        let Ok(mut new) = self.open(opening) else { return Start::Fails };
        let (mut until, mut ready) = (Instant::now() + opening.patience, false);
        loop {
            if let Some(how) = new.ended() {
                // Its last words may still be on the way.
                new.line.listen();
                return left(how, &new.line);
            }
            new.line.listen();
            if !ready && new.line.ready && new.ended().is_none() {
                // Now, while you're waiting for it. Later you may have gone on to something else, or closed it.
                step("Front");
                (ready, until) = (true, Instant::now() + opening.settle);
            }
            if Instant::now() >= until {
                if ready {
                    return Start::Works;
                }
                // It's the one this opened, and it isn't answering.
                drop(new.app.kill());
                drop(new.app.wait());
                return Start::Fails;
            }
        }
    }
}
fn left(how: ExitStatus, line: &Line) -> Start {
    // The system's way of asking a program to stop: closing its terminal, ⌃C and turning off.
    let asked = matches!(how.signal(), Some(1 | 2 | 15));
    match (asked || how.success(), line.ready) {
        (true, true) => Start::Works,
        // Ferry speaks before it can hear you quit. One that ends quietly without a word never ran any of its own code, and
        // if that counted as quitting, nothing would ever bring the old one back.
        (true, false) if asked || line.begun => Start::Left,
        _ => Start::Fails,
    }
}

/// Whether this start was counted as a try, and hasn't shown yet that it works.
static COUNTED: AtomicBool = AtomicBool::new(false);

/// What the app found when it opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Carry on.
    Fine,
    /// This version keeps failing. Close at once, and the helper puts the old one back.
    Leave,
}
impl Place {
    /// Said by the app as soon as it runs. If a helper is watching, it only has to hear that. If not, because the power
    /// went, this start counts as a try of its own.
    pub fn begin(&self) -> R<Found> {
        let Some(mut journal) = self.read() else { return Ok(Found::Fine) };
        // A helper that's watching lets go as soon as it hears this one, so whether there is one has to be known first.
        let held = self.lock(Duration::ZERO);
        say(Word::Begun);
        if held.is_none() || matches!(journal.phase, Phase::Good | Phase::Returned) {
            return Ok(Found::Fine);
        }
        let [at, beside] = self.seals().map(|seal| seal.map(|seal| seal.print));
        let next = journal.next(at.as_deref(), beside.as_deref());
        match next {
            // The helper has to do it. But never for an app that isn't the one this was an update of.
            Step::GoBack | Step::Exchange if next == Step::GoBack || journal.phase == Phase::Returning => {
                if self.may_come_back(&journal) {
                    return Ok(Found::Leave);
                }
                journal.took(Step::Forget);
            }
            // Whatever was about to move hasn't.
            Step::Exchange => journal.phase = Phase::Staged,
            Step::Try | Step::Returned => journal.took(next),
            // Somebody put another app here themselves. If its signature can't be read right now, that's for next time.
            Step::Forget if at.is_some() => journal.took(next),
            Step::Begin | Step::GoBack | Step::Rest | Step::Forget => return Ok(Found::Fine),
        }
        self.write(&journal)?;
        COUNTED.store(next == Step::Try, Ordering::SeqCst);
        Ok(Found::Fine)
    }
    /// Said by the app once its window is there.
    pub fn ready(&self) -> R<()> {
        let Some(mut journal) = self.read() else { return Ok(()) };
        say(Word::Ready);
        if !matches!(journal.phase, Phase::Swapping | Phase::Trying) {
            return Ok(());
        }
        // A helper that's watching decides that itself.
        let Some(_held) = self.lock(Duration::ZERO) else { return Ok(()) };
        self.settle();
        journal.started();
        self.write(&journal)?;
        // Not before it's written down. Quitting in between would leave a start that nobody took back.
        COUNTED.store(false, Ordering::SeqCst);
        Ok(())
    }
    /// Said by the app as it closes because you asked it to. If its window wasn't there yet, that start says nothing about it.
    pub fn quit(&self) -> R<()> {
        if !COUNTED.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        let Some(_held) = self.lock(Duration::from_secs(1)) else { return Ok(()) };
        let Some(mut journal) = self.read() else { return Ok(()) };
        journal.quit();
        self.write(&journal)
    }
}
/// The journal of an app nobody is trying to update, with the news in it marked as heard.
pub(crate) fn heard(place: &Place) -> R<()> {
    let Some(_held) = place.lock(Duration::from_secs(2)) else { return Ok(()) };
    let Some(mut journal) = place.read().filter(|j: &Journal| j.news().is_some()) else { return Ok(()) };
    journal.told = true;
    place.write(&journal)
}
