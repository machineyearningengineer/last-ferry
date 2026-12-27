//! Find out who has each page while the other lines keep copying.
use super::{Ferry, LOOK, Sources};
use crate::{coming::Note, copy::link, known, line::Stop, theirs};
use ferry_core::{Have, Print, crowd::Said, http::Thing};
use std::{path::Path, sync::Arc, thread, time::Instant};

impl Sources {
    /// Asks everybody who listed it what they have, now and then. Nobody waits for the answers.
    pub(super) fn look(self: &Arc<Sources>, home: &Path, note: &Note) -> crate::R<()> {
        if self.state().looked.is_some_and(|at| at.elapsed() < LOOK) {
            return Ok(());
        }
        let from = link(&note.from).ok();
        let by = from.as_ref().map(|place| place.by);
        let places = known::askable(home, from)?;
        let listed: Vec<Print> = self.twins.iter().copied().chain([self.release]).collect();
        let mut state = self.state();
        state.looked = Some(Instant::now());
        for at in places {
            let who = state.ferries.iter().position(|f| f.at == at).unwrap_or_else(|| {
                let mut lines = std::mem::take(&mut state.previous);
                lines.retain(|line| line.to(&at));
                state.ferries.push(Ferry { at: at.clone(), lines, asking: false, answered: None });
                state.crowd.join(by == Some(at.by) || theirs::listed(home, at.by, &listed))
            });
            let over = state.crowd.over(who);
            let Some(f) = state.ferries.get_mut(who).filter(|f| !over && !f.asking) else { continue };
            f.asking = true;
            let mut line = f.line();
            let all = Arc::clone(self);
            thread::spawn(move || {
                let asked = Instant::now();
                let bits = line.get(Thing::Have(all.release), all.pages.div_ceil(8) as u64);
                let stop = bits.as_ref().err().and_then(|e| e.downcast_ref());
                let have = bits.as_ref().ok().and_then(|bits| Have::read(bits, all.pages));
                let answered = have.as_ref().is_some_and(|h| h.count() == all.pages);
                let said = match have {
                    Some(have) => Said::Has(have),
                    None if matches!(stop, Some(Stop::Quiet)) => Said::Quiet,
                    None if !line.answers() => Said::Gone,
                    // It's on the shelf we're copying, so they say they have all of it.
                    None if who == 0 => Said::Has(Have::all(all.pages)),
                    None => Said::Unsure,
                };
                let mut state = all.state();
                if let (Said::Gone | Said::Quiet, Err(e)) = (&said, bits) {
                    state.blame(who, &e.to_string());
                }
                state.dark = if who == 0 { matches!(said, Said::Gone | Said::Quiet) } else { state.dark };
                state.crowd.says(who, said);
                if let Some(f) = state.ferries.get_mut(who) {
                    f.answered = answered.then_some(asked);
                    f.asking = false;
                    f.keep(line);
                }
                drop(state);
                all.moved.notify_all();
            });
        }
        Ok(())
    }
}
