//! Somebody who's come in, and the place they take up until they leave.
use super::{Site, lock};
use crate::door::Seat;
use std::net::IpAddr;

/// One guest's place at the door. It's given back however they leave.
pub(super) struct Guest<'a> {
    pub(super) site: &'a Site,
    pub(super) who: IpAddr,
    pub(super) seat: Seat,
    pub(super) shown: bool,
    /// They came from outside this home, through a router or a helper.
    pub(super) far: bool,
}
impl Guest<'_> {
    /// They've shown they're one of us.
    pub(super) fn known(&mut self) {
        if !self.shown {
            lock(self.site.door(self.far)).known(self.who, self.seat);
            (self.seat, self.shown) = (Seat::Known, true);
        }
    }
}
impl Drop for Guest<'_> {
    fn drop(&mut self) {
        let mut door = lock(self.site.door(self.far));
        door.leave(self.who, self.seat);
        // They never showed it, so the next one from there is anybody again. Their invitation may have ended.
        if !self.shown {
            door.forget(self.who);
        }
    }
}
