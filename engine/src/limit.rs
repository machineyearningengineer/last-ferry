//! How much this ferry sends other people in a day. Whoever owns it decides, and it starts with no limit.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    answers::now,
    shelf::Shelf,
    size,
};
use serde_json::json;
use std::{collections::HashMap, net::IpAddr};

pub(crate) const PAUSE: Action = Action {
    name: "pause",
    says: "Pause new guest requests. You and your paired devices can still read",
    needs: &[may("off", Kind::Yes, "Start sending again")],
    does: Does::Changes,
    run: crate::answers::pause,
};

pub(crate) const LIMIT: Action = Action {
    name: "limit",
    says: "How much this ferry may send other people in a day, and how much it has. No limit, unless you set one",
    needs: &[
        may("gigabytes", Kind::Number, "The most to send in a day. One person can never have more than half"),
        may("off", Kind::Yes, "Stop limiting it"),
    ],
    does: Does::Changes,
    run: limit,
};

const DAY: u64 = 86_400;
const GB: u64 = 1_000_000_000;
/// Additional guests share one counter once this many are tracked.
const NAMES: usize = 10_000;

#[derive(Default)]
struct Guest {
    charged: u64,
    completed: u64,
}

/// What was sent since a day began. It begins with the first thing sent after the last one ended, so it's never guessed
/// from anybody's clock on the wall.
#[derive(Default)]
pub(crate) struct Day {
    began: u64,
    sent: u64,
    each: HashMap<IpAddr, Guest>,
    overflow: Guest,
    prior: u64,
    peak: u64,
    completed: u64,
}
impl Day {
    /// Carries on after this program was closed and opened again.
    pub(crate) fn last(shelf: &Shelf) -> R<Day> {
        let reading = shelf.begin()?;
        let (began, sent) = kept(shelf)?;
        // Old versions only wrote the total. They can still read it and can
        // update it without refreshing the peak, so match both fields.
        let prior = shelf
            .own("sent_peak")?
            .and_then(|v| serde_json::from_str::<(u64, u64, u64)>(&v).ok())
            .filter(|&(day, total, peak)| (day, total) == (began, sent) && peak <= sent)
            .map_or(sent, |(_, _, peak)| peak);
        reading.finish()?;
        Ok(Day { began, sent, completed: sent, prior, peak: prior, ..Day::default() })
    }
    /// Counts `n` bytes before they're sent and says which day they're in, or says no. Nobody can have more than what's left for everybody else, so
    /// one person can't use up the day.
    #[must_use]
    pub(crate) fn take(&mut self, now: u64, who: IpAddr, n: u64, most: Option<u64>) -> Option<u64> {
        if now.abs_diff(self.began) >= DAY {
            *self = Day { began: now, ..Day::default() };
        }
        let sent = self.sent.saturating_add(n);
        let full = self.each.len() >= NAMES && !self.each.contains_key(&who);
        let charged = if full { self.overflow.charged } else { self.each.get(&who).map_or(0, |g| g.charged) };
        let theirs = self.prior.saturating_add(charged).saturating_add(n);
        if most.is_some_and(|most| most.checked_sub(sent).is_none_or(|left| theirs > left)) {
            return None;
        }
        self.sent = sent;
        let count = if full { &mut self.overflow } else { self.each.entry(who).or_default() };
        count.charged = charged.saturating_add(n);
        Some(self.began)
    }
    /// They left before it was all sent, so what they didn't get doesn't count.
    pub(crate) fn back(&mut self, day: u64, who: IpAddr, n: u64) {
        if day != self.began {
            return;
        }
        self.sent = self.sent.saturating_sub(n);
        let count = self.each.get_mut(&who).unwrap_or(&mut self.overflow);
        count.charged = count.charged.saturating_sub(n);
    }
    /// Persist only completed bytes so that a restart neither forgets the last
    /// transfer nor charges for an unfinished one. No guest identifiers are stored.
    pub(crate) fn finish(&mut self, shelf: &Shelf, day: u64, who: IpAddr, requested: u64, left: u64) -> R<()> {
        if day != self.began {
            return Ok(());
        }
        self.back(day, who, left);
        let sent = requested.saturating_sub(left);
        self.completed = self.completed.saturating_add(sent);
        let count = self.each.get_mut(&who).unwrap_or(&mut self.overflow);
        count.completed = count.completed.saturating_add(sent);
        self.peak = self.peak.max(self.prior.saturating_add(count.completed));
        let change = shelf.begin()?;
        shelf.set("sent", &json!([self.began, self.completed]).to_string())?;
        shelf.set("sent_peak", &json!([self.began, self.completed, self.peak]).to_string())?;
        change.finish()
    }
}
fn kept(shelf: &Shelf) -> R<(u64, u64)> {
    Ok(shelf.own("sent")?.map(|kept| serde_json::from_str(&kept)).transpose()?.unwrap_or_default())
}
/// The most to send in a day, in bytes.
pub(crate) fn most(shelf: &Shelf) -> R<Option<u64>> {
    Ok(shelf.own("limit")?.and_then(|kept| kept.parse().ok()))
}
/// How much was sent today, and how long until the next day begins.
fn today(shelf: &Shelf) -> R<(u64, u64)> {
    let (began, sent) = kept(shelf)?;
    let gone = now().abs_diff(began);
    Ok(if gone < DAY { (sent, DAY - gone) } else { (0, DAY) })
}

fn limit(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    match (a.number("gigabytes"), a.yes("off")) {
        (Some(_), true) => return Err("Say how many gigabytes, or --off, not both".into()),
        (Some(0), _) => return Err("To pause guest requests, use `ferry pause`".into()),
        (Some(n), _) => shelf.set("limit", &n.saturating_mul(GB).to_string())?,
        (None, true) => shelf.set("limit", "")?,
        (None, false) => {}
    }
    let (most, (sent, left)) = (most(&shelf)?, today(&shelf)?);
    let text = match most {
        None => format!("No limit. {} sent today. `ferry limit --gigabytes 20` sets one", size(sent)),
        Some(most) => {
            format!("{} of {} sent today. The next day begins in {} hours", size(sent), size(most), left.div_ceil(3600))
        }
    };
    Ok(Answer::new(json!({ "sent_today": sent, "limit": most, "next_day_in": left }), text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::{collection::vec, prelude::*};

    proptest! {
        /// Whatever people ask for, in any order, and whenever they leave.
        #[test]
        fn a_day_never_goes_over(most in 1..2000u64, asks in vec((0..6u8, 0..900u64, any::<bool>()), 1..80)) {
            let mut day = Day::default();
            let mut real = HashMap::<u8, u64>::new();
            for (who, n, stays) in asks {
                let at = IpAddr::from([10, 0, 0, who]);
                if let Some(when) = day.take(DAY * 9, at, n, Some(most)) {
                    let got = if stays { n } else { n / 2 };
                    day.back(when, at, n - got);
                    *real.entry(who).or_default() += got;
                }
                let sent: u64 = real.values().sum();
                prop_assert_eq!(day.sent, sent);
                prop_assert!(sent <= most);
                // Somebody new always gets something, until there's next to nothing left.
                let new = IpAddr::from([10, 0, 1, 0]);
                prop_assert!(day.take(DAY * 9, new, (most - sent) / 2, Some(most)).is_some());
                day.back(DAY * 9, new, (most - sent) / 2);
            }
        }
    }
    #[test]
    fn one_person_leaves_half_and_tomorrow_is_new() {
        let (mut day, ann, ben) = (Day::default(), IpAddr::from([10, 0, 0, 1]), IpAddr::from([10, 0, 0, 2]));
        let mut may = |now, who, n, most| day.take(now, who, n, most).is_some();
        assert!(may(DAY, ann, 50, Some(100)) && !may(DAY, ann, 1, Some(100)));
        assert!(may(DAY, ben, 25, Some(100)) && !may(DAY, ben, 1, Some(100)));
        assert!(!may(DAY * 2 - 1, ann, 1, Some(100)) && may(DAY * 2, ann, 50, Some(100)));
        assert!(may(DAY * 2, ann, u64::MAX, None) && !may(DAY * 2, ben, 1, Some(100)), "no limit still counts");
        // Somebody who began yesterday and leaves today doesn't make today longer.
        day.back(DAY, ann, u64::MAX);
        assert_eq!(day.sent, u64::MAX);
    }
}

#[cfg(test)]
mod persistence;
