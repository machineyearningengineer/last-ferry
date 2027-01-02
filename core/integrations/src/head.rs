//! The top of a request from another app, cut into its parts. None of it has been believed yet.
extern crate alloc;
use alloc::vec::Vec;
use core::str;

/// What every question has.
pub(crate) struct Top<'a> {
    pub(crate) method: &'a str,
    pub(crate) path: &'a str,
    /// How many bytes come after it.
    pub(crate) size: u64,
    /// They may ask something else on this line.
    pub(crate) stay: bool,
    lines: Vec<(&'a str, &'a str)>,
}
impl<'a> Top<'a> {
    /// Nothing, if it isn't HTTP/1, or doesn't plainly say how long it is.
    pub(crate) fn read(head: &'a [u8]) -> Option<Top<'a>> {
        let mut lines = str::from_utf8(head).ok()?.split("\r\n");
        let mut first = lines.next()?.split(' ');
        let (method, path, version, None) = (first.next()?, first.next()?, first.next()?, first.next()) else {
            return None;
        };
        let stay = match version {
            "HTTP/1.1" => true,
            "HTTP/1.0" => false,
            _ => return None,
        };
        let lines = lines.filter_map(|line| line.split_once(':')).map(|(name, value)| (name, value.trim())).collect();
        let mut top = Top { method, path, size: 0, stay, lines };
        if top.all("transfer-encoding").next().is_some() {
            return None;
        }
        if top.all("content-length").next().is_some() {
            top.size = number(top.one("content-length")?)?;
        }
        let over = top.all("connection").any(|value| value.eq_ignore_ascii_case("close"));
        top.stay = stay && !over;
        Some(top)
    }
    fn all(&self, name: &str) -> impl Iterator<Item = &'a str> {
        self.lines.iter().filter(move |(one, _)| one.eq_ignore_ascii_case(name)).map(|(_, value)| *value)
    }
    /// What a line says, if it's there once.
    pub(crate) fn one(&self, name: &str) -> Option<&'a str> {
        let mut all = self.all(name);
        all.next().filter(|_| all.next().is_none())
    }
}
/// `parse` takes a plus, and there's only one way to write a number.
pub(crate) fn number<T: str::FromStr>(text: &str) -> Option<T> {
    text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse().ok())?
}
