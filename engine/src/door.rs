//! Who may come in, and how many at once.
use std::{collections::HashMap, net::IpAddr};

/// The places a ferry has for guests. One address can't take them all.
#[derive(Debug)]
pub(crate) struct Door {
    each: usize,
    free: usize,
    inside: HashMap<IpAddr, usize>,
}
impl Door {
    /// `all` places, and at most `each` for one address.
    pub(crate) fn new(all: usize, each: usize) -> Door {
        Door { each, free: all, inside: HashMap::new() }
    }
    /// Takes a place, or says no.
    #[must_use]
    pub(crate) fn enter(&mut self, who: IpAddr) -> bool {
        let taken = self.inside.get(&who).copied().unwrap_or(0);
        let (Some(free), true) = (self.free.checked_sub(1), taken < self.each) else { return false };
        self.free = free;
        self.inside.insert(who, taken.saturating_add(1));
        true
    }
    /// Gives a place back. Leaving twice, or without having come in, changes nothing.
    pub(crate) fn leave(&mut self, who: IpAddr) {
        let Some(taken) = self.inside.get_mut(&who) else { return };
        *taken = taken.saturating_sub(1);
        if *taken == 0 {
            self.inside.remove(&who);
        }
        self.free = self.free.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::{collection::vec, prelude::*};

    proptest! {
        /// The door agrees with the simplest possible count, whatever order people come and go in.
        #[test]
        fn the_door_counts_correctly(steps in vec((0..5u8, any::<bool>()), 0..200)) {
            let (mut door, mut real) = (Door::new(6, 3), HashMap::<u8, usize>::new());
            for (who, coming) in steps {
                let ip = IpAddr::from([10, 0, 0, who]);
                let mine = real.get(&who).copied().unwrap_or(0);
                if coming {
                    let room = real.values().sum::<usize>() < 6 && mine < 3;
                    prop_assert_eq!(door.enter(ip), room);
                    real.insert(who, mine + usize::from(room));
                } else {
                    door.leave(ip);
                    real.insert(who, mine.saturating_sub(1));
                }
            }
        }
    }
}
