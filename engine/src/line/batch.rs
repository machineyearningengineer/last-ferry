use super::{Line, PIECE, Print, Thing, http};
use std::io::Write;

impl Line {
    /// A ferry answers in order. Send just the questions together, then read each list as usual.
    /// Keep the whole write small even with a long host name. Plain servers may close after one reply.
    pub(crate) fn ahead(&mut self, files: &[Print]) {
        self.discard_pending();
        let Some(s) = self.on.as_mut().filter(|_| !self.to.plain && !self.serial && files.len() > 1) else { return };
        let mut words = String::new();
        for &file in files {
            let ask = http::ask(Thing::File(file), &self.to.host, 0);
            if words.len() + ask.len() > http::HEAD {
                break;
            }
            words.push_str(&ask);
            self.asked.push_back(file);
        }
        if self.asked.len() < 2 {
            self.asked.clear();
            return;
        }
        s.get_mut().give(PIECE);
        if s.get_mut().write_all(words.as_bytes()).is_err() {
            self.discard_pending();
        }
    }
}
