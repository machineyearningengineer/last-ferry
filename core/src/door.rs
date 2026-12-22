//! Who may come in, and how many at once.
use alloc::collections::BTreeMap;
use core::net::{IpAddr, Ipv6Addr};

/// The places a ferry has for guests. One address can't take them all.
#[derive(Debug)]
pub struct Door {
    each: usize,
    free: usize,
    inside: BTreeMap<IpAddr, usize>,
}
impl Door {
    /// `all` places, and at most `each` for one address.
    pub fn new(all: usize, each: usize) -> Door {
        Door { each, free: all, inside: BTreeMap::new() }
    }
    /// Takes a place, or says no.
    #[must_use]
    pub fn enter(&mut self, who: IpAddr) -> bool {
        let taken = self.inside.get(&who).copied().unwrap_or(0);
        let (Some(free), true) = (self.free.checked_sub(1), taken < self.each) else { return false };
        self.free = free;
        self.inside.insert(who, taken.saturating_add(1));
        true
    }
    /// Gives a place back. Leaving twice, or without having come in, changes nothing.
    pub fn leave(&mut self, who: IpAddr) {
        let Some(taken) = self.inside.get_mut(&who) else { return };
        *taken = taken.saturating_sub(1);
        if *taken == 0 {
            self.inside.remove(&who);
        }
        self.free = self.free.saturating_add(1);
    }
    /// How many are inside.
    pub fn guests(&self) -> usize {
        self.inside.values().sum()
    }
}

/// Another website could point its own name at your computer to read your shelf. Only plain addresses, and names on
/// your own network, get in.
pub fn welcome(host: &str) -> bool {
    if let Some((inside, _)) = host.strip_prefix('[').and_then(|v6| v6.split_once(']')) {
        return inside.parse::<Ipv6Addr>().is_ok();
    }
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name).to_ascii_lowercase();
    name.parse::<IpAddr>().is_ok() || name == "localhost" || name.ends_with(".local")
}
