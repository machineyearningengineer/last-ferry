//! Who may come in, and how many at once.
use std::{
    collections::{HashMap, HashSet},
    net::IpAddr,
};

/// Which places somebody's in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Seat {
    /// The ones anybody may take.
    New,
    /// They've shown who they are, or somebody at their address has.
    Known,
}

/// The places a ferry has for guests. One address can't take them all, and neither can people we don't know.
#[derive(Debug)]
pub(crate) struct Door {
    each: usize,
    few: usize,
    free: usize,
    new: usize,
    inside: HashMap<IpAddr, usize>,
    known: HashSet<IpAddr>,
}
/// Addresses to remember. Past this we start again, and everybody's new once more.
const MOST: usize = 1000;

impl Door {
    /// `all` places, and `kept` that only people we know can have. One address gets `each`, or `few` until we know it.
    pub(crate) fn new(all: usize, each: usize, few: usize, kept: usize) -> Door {
        Door { each, few, free: all, new: all.saturating_sub(kept), inside: HashMap::new(), known: HashSet::new() }
    }
    /// Takes a place, or says no.
    #[must_use]
    pub(crate) fn enter(&mut self, who: IpAddr) -> Option<Seat> {
        let taken = self.inside.get(&who).copied().unwrap_or(0);
        let free = self.free.checked_sub(1).filter(|_| taken < self.each)?;
        let seat = if who.is_loopback() || self.known.contains(&who) {
            Seat::Known
        } else {
            self.new = self.new.checked_sub(1).filter(|_| taken < self.few)?;
            Seat::New
        };
        self.free = free;
        self.inside.insert(who, taken.saturating_add(1));
        Some(seat)
    }
    /// They've shown who they are. If they were in one of the places for anybody, somebody else can have it.
    pub(crate) fn known(&mut self, who: IpAddr, seat: Seat) {
        if seat == Seat::New {
            self.new = self.new.saturating_add(1);
        }
        if self.known.len() >= MOST {
            self.known.clear();
        }
        self.known.insert(who);
    }
    /// Whoever's there now couldn't show who they are.
    pub(crate) fn forget(&mut self, who: IpAddr) {
        self.known.remove(&who);
    }
    /// Gives a place back. Leaving twice, or without having come in, changes nothing.
    pub(crate) fn leave(&mut self, who: IpAddr, seat: Seat) {
        let Some(taken) = self.inside.get_mut(&who) else { return };
        *taken = taken.saturating_sub(1);
        if *taken == 0 {
            self.inside.remove(&who);
        }
        self.free = self.free.saturating_add(1);
        if seat == Seat::New {
            self.new = self.new.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::{collection::vec, prelude::*};

    proptest! {
        /// The door agrees with the simplest possible count, whatever order people come and go in, and strangers never get
        /// the places that are kept.
        #[test]
        fn the_door_counts_correctly(steps in vec((0..5u8, 0..4u8), 0..200)) {
            let (mut door, mut inside, mut met) = (Door::new(6, 3, 2, 2), Vec::<(u8, Seat)>::new(), HashSet::new());
            for (who, what) in steps {
                let ip = IpAddr::from([10, 0, 0, who]);
                let mine = inside.iter().position(|(one, _)| *one == who);
                if what == 0 {
                    let new = inside.iter().filter(|(_, seat)| *seat == Seat::New).count();
                    let taken = inside.iter().filter(|(one, _)| *one == who).count();
                    let room = inside.len() < 6 && taken < if met.contains(&who) { 3 } else { 2 };
                    let seat = if met.contains(&who) { Seat::Known } else { Seat::New };
                    let got = door.enter(ip);
                    prop_assert_eq!(got, (room && (seat == Seat::Known || new < 4)).then_some(seat));
                    inside.extend(got.map(|seat| (who, seat)));
                } else if what == 3 {
                    door.forget(ip);
                    met.remove(&who);
                } else if let Some(at) = mine {
                    if what == 1 {
                        door.leave(ip, inside.swap_remove(at).1);
                    } else {
                        door.known(ip, inside[at].1);
                        inside[at].1 = Seat::Known;
                        met.insert(who);
                    }
                } else {
                    door.leave(ip, Seat::New);
                }
            }
        }
    }
    /// Strangers at several addresses take everything they can. Your phone still gets in, and so does somebody new to us.
    #[test]
    fn a_few_strangers_cant_fill_the_door() {
        let (mut door, at) = (Door::new(256, 32, 16, 64), |n| IpAddr::from([10, 0, 0, n]));
        assert_eq!(door.enter(at(1)), Some(Seat::New));
        door.known(at(1), Seat::New);
        for who in 2..9 {
            assert_eq!((0..99).filter(|_| door.enter(at(who)).is_some()).count(), 16);
        }
        assert_eq!(door.enter(at(9)), Some(Seat::New), "a guest who hasn't shown their invitation yet");
        for who in 10..99 {
            while door.enter(at(who)).is_some() {}
        }
        assert_eq!(door.enter(at(1)), Some(Seat::Known), "a phone we know");
        door.forget(at(1));
        assert_eq!(door.enter(at(1)), None, "and once its invitation has ended");
    }
}
