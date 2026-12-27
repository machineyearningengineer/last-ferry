//! One place inside a release, shared by bookmarks, links, comments and reading progress.
use crate::{Place, Print, format::File, kind::things};
use alloc::string::{String, ToString};

impl Place {
    /// Read a compact place or an old picture number. A fact holds at most 500 bytes.
    pub fn read(raw: &str) -> Option<Self> {
        if raw.len() > 500 {
            return None;
        }
        let place = if raw.trim_start().starts_with('{') {
            serde_json::from_str(raw).ok()?
        } else {
            let file = serde_json::from_str::<u64>(raw).ok()?;
            Self { file, page: None, seconds: None, part: None, characters: None, words: None }
        };
        place.write().map(|_| place)
    }
    /// Keep plain file numbers readable by older devices. Refuse incomplete or mixed positions.
    pub fn write(&self) -> Option<String> {
        if !(1..=5000).contains(&self.file) {
            return None;
        }
        match (self.page, self.seconds, &self.part, self.characters, &self.words) {
            (None, None, None, None, None) => return Some(self.file.to_string()),
            (Some(1..), None, None, None, None) | (None, Some(_), None, None, None) => {}
            (None, None, Some(part), Some(_), Some(words))
                if !words.trim().is_empty()
                    && !part.contains(['\\', ':'])
                    && !part.contains(char::is_control)
                    && !part.split('/').any(|p| matches!(p, "" | "." | "..")) => {}
            _ => return None,
        }
        serde_json::to_string(self).ok().filter(|raw| raw.len() <= 500)
    }
    /// All pieces of this file. A picture is a whole page. Only a viewer knows a document's length.
    pub fn target<'a>(&self, files: &'a [File]) -> Option<&'a [File]> {
        self.write()?;
        let file = *things(files)?.get(usize::try_from(self.file.checked_sub(1)?).ok()?)?;
        let whole = self.page.is_none() && self.seconds.is_none() && self.part.is_none();
        (whole || file.first()?.kind.picture().is_none()).then_some(file)
    }
    /// Nearest exact quotation in this part's plain text, in Unicode scalars. An earlier match wins a tie.
    pub fn find(&self, text: &str) -> Option<usize> {
        self.write()?;
        let (at, words) = (usize::try_from(self.characters?).ok()?, self.words.as_deref()?);
        occurrences(text, words).min_by_key(|n| n.abs_diff(at))
    }
    /// Resolve a private passage in the supplied release, file and part. Try the saved
    /// release first, where the quotation must start at the saved Unicode scalar offset.
    /// In an explicitly selected revision it must occur exactly once in the same part.
    pub fn passage(
        &self,
        saved: Print,
        selected_revision: Option<Print>,
        release: Print,
        file: u64,
        part: &str,
        text: &str,
    ) -> Option<usize> {
        if file != self.file || part != self.part.as_deref()? {
            return None;
        }
        self.write()?;
        let words = self.words.as_deref()?;
        if release == saved {
            let at = usize::try_from(self.characters?).ok()?;
            let (byte, _) = text.char_indices().nth(at)?;
            return text.get(byte..)?.starts_with(words).then_some(at);
        }
        if selected_revision != Some(release) {
            return None;
        }
        let mut matches = occurrences(text, words);
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }
}

// Test each scalar boundary so adjacent matches can overlap.
fn occurrences<'a>(text: &'a str, words: &'a str) -> impl Iterator<Item = usize> + 'a {
    text.char_indices().enumerate().filter_map(move |(n, (byte, _))| text.get(byte..)?.starts_with(words).then_some(n))
}
