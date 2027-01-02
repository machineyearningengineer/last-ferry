//! Asks where Ferry is published what the newest one is, and fetches it. Only ever when somebody asked.
use crate::{
    R,
    note::{MOST, Promise},
};
use ferry_renewal::{Channel, Seen, Want, accept, newest};
use serde::Deserialize;
use std::{
    io::{self, Read},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};
use ureq::{
    Agent,
    config::Config,
    http::Uri,
    tls::{RootCerts, TlsConfig},
};

/// The list of versions. It's read whole, and so is one build's promise.
const MOST_LIST: u64 = 8 << 20;
/// The longest either of those may take, and then the whole download. Something that only trickles in would never end.
const LONGEST: [Duration; 2] = [Duration::from_secs(60), Duration::from_secs(30 * 60)];
/// How soon somebody who pressed Cancel is heard.
const SOON: Duration = Duration::from_millis(100);
/// How much of what somebody wrote about a version is worth showing.
const MOST_NOTES: usize = 4000;

/// One published version, as far as this cares.
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}
/// The newest version on a channel.
#[derive(Clone, Debug)]
pub struct Newest {
    /// `0.1.0`
    pub version: String,
    /// When, as 2027-01-01T00:00:00Z.
    pub published: String,
    /// What changed. Nobody signed this, so it's only ever shown as plain words.
    pub notes: String,
    /// The signed promise and the ZIP, if there's one for this computer.
    files: Option<[String; 2]>,
}
/// Where versions are published.
pub struct Feed {
    agent: Agent,
    at: String,
    near: bool,
    /// The longest a list may take, and the download.
    pub longest: [Duration; 2],
    /// Set while something is on its way, it ends that.
    pub stop: Arc<AtomicBool>,
}
/// What's on its way. It's fetched on a thread of its own, so that nobody has to wait for a server that has gone quiet.
struct Arriving {
    parts: Receiver<Result<Vec<u8>, &'static str>>,
    /// What came last, and how much of that has been read.
    part: (Vec<u8>, usize),
    until: Instant,
    stop: Arc<AtomicBool>,
}
impl Arriving {
    /// The next part. An empty one is the end.
    fn next(&mut self) -> Result<Vec<u8>, &'static str> {
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return Err("You stopped it. Nothing was changed");
            }
            if Instant::now() >= self.until {
                return Err("That took too long, so Ferry stopped. Nothing was changed");
            }
            match self.parts.recv_timeout(SOON) {
                Ok(part) => return part,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(HALFWAY),
            }
        }
    }
}
impl Read for Arriving {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if self.part.1 == self.part.0.len() {
            self.part = (self.next().map_err(io::Error::other)?, 0);
        }
        let n = self.part.0.get(self.part.1..).unwrap_or_default().read(to)?;
        self.part.1 += n;
        Ok(n)
    }
}
const HALFWAY: &str = "The download stopped halfway. Nothing was changed";
impl Feed {
    /// This address has to be one that can't be read or changed on the way. One on this computer is fine without.
    pub fn new(at: &str) -> R<Feed> {
        let near = near(at);
        if !near && !at.starts_with("https://") {
            return Err("This Ferry doesn’t know where new versions are published".into());
        }
        let crypto = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let tls =
            TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).unversioned_rustls_crypto_provider(crypto);
        let some = |n| Some(Duration::from_secs(n));
        let config = Config::builder()
            .tls_config(tls.build())
            .https_only(!near)
            .max_redirects(5)
            .user_agent("ferry")
            .timeout_resolve(some(10))
            .timeout_connect(some(10))
            .timeout_recv_response(some(30))
            .timeout_per_read(some(30));
        Ok(Feed { agent: config.build().into(), at: at.into(), near, longest: LONGEST, stop: Arc::default() })
    }
    fn get(&self, at: &str, longest: Duration) -> R<impl Read + use<>> {
        if !at.starts_with("https://") && !(self.near && near(at)) {
            return Err("The list of versions leads somewhere Ferry doesn’t trust".into());
        }
        let (send, parts) = sync_channel(4);
        let ask = self.agent.get(at);
        // It ends by itself: with the last part, or with the first one nobody is waiting for.
        thread::spawn(move || {
            let got = ask.call().map_err(|e| match e {
                ureq::Error::StatusCode(403 | 429) => "Too many people asked from here. Try again in an hour",
                ureq::Error::StatusCode(_) => "Ferry’s page of versions isn’t working right now. Try again later",
                _ => "Ferry couldn’t reach its page of versions. Check that you’re online",
            });
            let mut from = match got {
                Ok(got) => got.into_body().into_reader(),
                Err(why) => return drop(send.send(Err(why))),
            };
            loop {
                let mut part = vec![0; 1 << 16];
                let n = from.read(&mut part);
                part.truncate(*n.as_ref().unwrap_or(&0));
                let last = part.is_empty();
                if send.send(n.map(|_| part).map_err(|_| HALFWAY)).is_err() || last {
                    return;
                }
            }
        });
        Ok(Arriving { parts, part: (vec![], 0), until: Instant::now() + longest, stop: Arc::clone(&self.stop) })
    }
    fn whole(&self, at: &str, most: u64) -> R<Vec<u8>> {
        let mut raw = vec![];
        let [longest, _] = self.longest;
        if self.get(at, longest)?.take(most + 1).read_to_end(&mut raw)? as u64 > most {
            return Err("The list of versions is too long to be real".into());
        }
        Ok(raw)
    }
    /// The newest on this channel, or nothing if it has none. `target` is the kind of computer.
    pub fn newest(&self, channel: Channel, target: &str) -> R<Option<Newest>> {
        let all: Vec<Release> = serde_json::from_slice(&self.whole(&self.at, MOST_LIST)?)
            .map_err(|_| "Ferry didn’t understand its page of versions. Try again later")?;
        let mut all: Vec<_> = all.into_iter().filter(|one| !one.draft).collect();
        let published = |one: &Release| one.published_at.clone().unwrap_or_default();
        let seen: Vec<_> = all.iter().map(|r| Seen { tag: r.tag_name.clone(), published: published(r) }).collect();
        let Some(one) = newest(&seen, channel).map(|n| all.swap_remove(n)) else { return Ok(None) };
        let file = |end: &str| {
            let name = format!("Ferry-{target}.{end}");
            one.assets.iter().find(|a| a.name == name).map(|a| a.browser_download_url.clone())
        };
        Ok(Some(Newest {
            version: one.tag_name.trim_start_matches('v').into(),
            published: published(&one),
            notes: plain(one.body.as_deref().unwrap_or_default()),
            files: file("json").zip(file("zip")).map(Into::into),
        }))
    }
    /// What the promise says, if this app would take it. The page and the promise have to name the same version.
    pub fn build(&self, newest: &Newest, want: &Want<'_>) -> R<Promise> {
        let [promise, _] = newest.files.as_ref().ok_or("There’s no Mac download for this version yet")?;
        let raw = self.whole(promise, MOST)?;
        let build = accept(&raw, want)?;
        if build.version != newest.version {
            return Err("This update isn’t the version it’s published as. Nothing was installed".into());
        }
        Ok(Promise { build, raw })
    }
    /// The ZIP. Nothing about it is believed until it's been checked against the promise.
    pub fn zip(&self, newest: &Newest) -> R<impl Read + use<>> {
        let [_, zip] = newest.files.as_ref().ok_or("There’s no Mac download for this version yet")?;
        let [_, longest] = self.longest;
        self.get(zip, longest)
    }
}
/// Whether it's on this computer.
fn near(at: &str) -> bool {
    let Ok(at) = at.parse::<Uri>() else { return false };
    at.scheme_str() == Some("http") && at.host() == Some("127.0.0.1")
}
/// Notes as a person would read them. GitHub adds its own heading, who did each thing with a link, and a link to all of it.
fn plain(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control() || *c == '\n').collect();
    let mut lines: Vec<String> = vec![];
    for line in text.lines().map(|line| line.trim().replace("**", "")) {
        let line = line.trim_start_matches('#').trim_start();
        if line == "What's Changed" || line.starts_with("Full Changelog: ") {
            continue;
        }
        let by = line.rsplit_once(" by @").filter(|(_, who)| who.contains(" in https://github.com/"));
        let line = by.map_or(line, |(what, _)| what);
        let point = line.strip_prefix("* ").or_else(|| line.strip_prefix("- "));
        if !line.is_empty() || lines.last().is_some_and(|last| !last.is_empty()) {
            lines.push(point.map_or_else(|| line.into(), |what| format!("• {what}")));
        }
    }
    lines.join("\n").chars().take(MOST_NOTES).collect::<String>().trim().into()
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn notes_are_what_changed_and_nothing_else() {
        let github = "## What's Changed\r\n* Stand by @ the dock by @a-b in https://github.com/a/b/pull/1\r\n- **Two** things\r\n\r\n\r\n\
            ### More\r\nSent by @a\r\n\r\n**Full Changelog**: https://github.com/a/b/compare/v1...v2";
        assert_eq!(plain(github), "• Stand by @ the dock\n• Two things\n\nMore\nSent by @a");
        assert_eq!(plain(&"é".repeat(9000)).chars().count(), super::MOST_NOTES);
    }
}
