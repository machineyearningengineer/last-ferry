//! Everything that may be wrong with a download, and a disk with no room. The app you have is never touched.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing, missing_docs)]
mod lab;
use ferry_renew::{Feed, Place, TARGET, about, seal, take, whole};
use ferry_renewal::{Channel, Phase, Version, Want};
use lab::{Lab, NEW, OLD, key, opening, promise, run};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

/// Not a test of its own. The apps in the others are this.
#[test]
fn a_stand_in() {
    lab::act();
}
fn refused(place: &Place, build: &ferry_renew::Promise, zip: &[u8], says: &str) {
    let before = seal(&place.app);
    place.prepare().unwrap();
    let held = place.lock(Duration::ZERO).unwrap();
    let why = take(place, build, zip, &held).unwrap_err().to_string();
    assert!(why.contains(says), "{why}");
    assert!(whole(&place.app) && seal(&place.app) == before);
    let left: Vec<_> = fs::read_dir(&place.dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["lock"], "nothing else is left behind");
    assert!(place.read().is_none());
}
#[test]
fn a_download_that_is_cut_off_changed_or_something_else_is_thrown_away() {
    let lab = Lab::new();
    let (place, zip) = lab.pair("works");
    let (key, mut other) = (key(1), zip.clone());
    let good = promise(NEW, &zip, &key);
    refused(&place, &good, &zip[..zip.len() / 2], "stopped halfway");
    refused(&place, &good, &[], "stopped halfway");
    refused(&place, &good, &[&zip[..], b"!"].concat(), "isn’t what Ferry signed");
    *other.last_mut().unwrap() ^= 1;
    refused(&place, &good, &other, "isn’t what Ferry signed");
    // Signed, but not an app, or not the version it says, or the app you have already.
    refused(&place, &promise(NEW, b"not a zip", &key), b"not a zip", "couldn’t be unpacked");
    let later = "0.1.0-edge.202701030100.g3333333";
    refused(&place, &promise(later, &zip, &key), &zip, "isn’t the app it says it is");
    let same = lab.zip(OLD, "works");
    refused(&place, &promise(OLD, &same, &key), &same, "isn’t the app it says it is");
}
#[test]
fn an_app_whose_files_do_not_match_its_signature_or_its_name_is_thrown_away() {
    let lab = Lab::new();
    let (place, _) = lab.pair("works");
    let (made, zip) = (lab.0.join("made/Ferry.app"), lab.0.join("made.zip"));
    let pack = || {
        drop(fs::remove_file(&zip));
        run(Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent"]).arg(&made).arg(&zip));
        fs::read(&zip).unwrap()
    };
    lab::app(&made, NEW, "works");
    fs::write(made.join("Contents/Resources/how"), "hangs").unwrap();
    let raw = pack();
    refused(&place, &promise(NEW, &raw, &key(1)), &raw, "isn’t the app it says it is");
    let list = made.join("Contents/Info.plist");
    run(Command::new("/usr/bin/plutil")
        .args(["-replace", "CFBundleIdentifier", "-string", "org.example.other"])
        .arg(list));
    run(Command::new("/usr/bin/codesign").args(["-fs", "-"]).arg(&made));
    let raw = pack();
    refused(&place, &promise(NEW, &raw, &key(1)), &raw, "isn’t the app it says it is");
}

/// A small disk of its own. It never shows up in the Finder, and it's gone afterwards.
struct Disk(Lab, std::path::PathBuf);
impl Disk {
    fn new(size: &str, kind: &str) -> Disk {
        let lab = Lab::new();
        let (image, at) = (lab.0.join("disk.dmg"), lab.0.join("disk"));
        run(Command::new("/usr/bin/hdiutil")
            .args(["create", "-size", size, "-fs", kind, "-volname", "renew"])
            .arg(&image));
        run(Command::new("/usr/bin/hdiutil").args(["attach", "-nobrowse", "-mountpoint"]).arg(&at).arg(&image));
        Disk(lab, at)
    }
    /// Takes the room that's left. The disk itself keeps back a few blocks.
    fn fill(&self) {
        for size in [1 << 20, 1 << 12] {
            let mut file = fs::OpenOptions::new().create(true).append(true).open(self.1.join("filler")).unwrap();
            while file.write_all(&vec![7; size]).is_ok() {}
            drop(file.sync_all());
        }
    }
}
impl Drop for Disk {
    fn drop(&mut self) {
        // A stand-in that loses its disk while it runs never ends, so it gets time to finish first.
        let off = |how: &[&str]| Command::new("/usr/bin/hdiutil").arg("detach").args(how).arg(&self.1).output();
        for n in 0..40 {
            if off(if n < 35 { &[] } else { &["-force"] }).is_ok_and(|done| done.status.success()) {
                break;
            }
            thread::sleep(Duration::from_millis(300));
        }
    }
}
fn on(disk: &Disk, how: &str) -> (Place, Vec<u8>) {
    lab::app(&disk.1.join("Ferry.app"), OLD, "works");
    (Place::new(&disk.1.join("Ferry.app")).unwrap(), disk.0.zip(NEW, how))
}
#[test]
fn a_full_disk_stops_an_update_before_it_starts() {
    let disk = Disk::new("200m", "APFS");
    let (place, zip) = on(&disk, "works");
    place.prepare().unwrap();
    drop(place.lock(Duration::ZERO).unwrap());
    disk.fill();
    refused(&place, &promise(NEW, &zip, &key(1)), &zip, "enough room");
}
#[test]
fn a_disk_that_cannot_swap_two_folders_says_so_before_anything_moves() {
    let disk = Disk::new("200m", "HFS+");
    let (place, zip) = on(&disk, "works");
    refused(&place, &promise(NEW, &zip, &key(1)), &zip, "this kind of disk");
}
#[test]
fn a_disk_that_fills_up_later_still_has_the_new_one() {
    fills_up("works");
}
#[test]
fn a_disk_that_fills_up_later_still_gets_the_old_one_back() {
    fills_up("crashes");
}
/// Nothing new can be written in a locked folder, whoever it belongs to.
fn locked(dir: &Path, yes: bool) {
    fs::set_permissions(dir, fs::Permissions::from_mode(if yes { 0o500 } else { 0o700 })).unwrap();
}
fn fills_up(how: &str) {
    let disk = Disk::new("400m", "APFS");
    let (place, zip) = on(&disk, how);
    place.prepare().unwrap();
    let held = place.lock(Duration::ZERO).unwrap();
    take(&place, &promise(NEW, &zip, &key(1)), zip.as_slice(), &held).unwrap();
    let (mut moved, mut tries) = (false, 0);
    // It fills up once the new one is in place, so nothing more can be written down.
    let mut fill = |step: &str| {
        tries += usize::from(step == "Try");
        if step == "Exchanged" && !moved {
            moved = true;
            // The few blocks a disk keeps back may be enough for something small, so that's stopped for
            // certain. It comes first, because a disk that's really full has no room for this either.
            if how == "works" {
                locked(&place.dir, true);
            } else {
                fs::create_dir(place.dir.join("journal.part")).unwrap();
            }
            disk.fill();
        }
    };
    drop(place.keep(held, &opening(30_000), &mut fill));
    assert_eq!(tries, if how == "works" { 1 } else { 2 }, "one that started was tried again");
    // Nothing could be written down, apart from a file's other name, which says not to try this one again.
    assert_eq!(place.read().unwrap().phase, if how == "works" { Phase::Swapping } else { Phase::Returning });
    assert!(whole(&place.app));
    let version = about(&place.app, "FerryVersion").unwrap();
    assert_eq!(version, if how == "works" { NEW } else { OLD });
    fs::remove_file(disk.1.join("filler")).unwrap();
    if how == "works" {
        locked(&place.dir, false);
    } else {
        fs::remove_dir(place.dir.join("journal.part")).unwrap();
    }
    // With room again, the next start finds out how it ended by looking at what's there.
    while place.open_elsewhere(&opening(0).program).unwrap() {
        thread::sleep(Duration::from_millis(50));
    }
    place.begin().unwrap();
    place.ready().unwrap();
    assert_eq!(place.read().unwrap().phase, if how == "works" { Phase::Good } else { Phase::Returned });
}

/// A page of versions on this computer. It counts who asks.
fn page(files: Vec<(&'static str, Vec<u8>)>) -> (String, Arc<AtomicUsize>) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, count) = (format!("http://{}", door.local_addr().unwrap()), Arc::new(AtomicUsize::new(0)));
    let (here, asked) = (at.clone(), Arc::clone(&count));
    thread::spawn(move || {
        for to in door.incoming() {
            let (mut to, mut head) = (to.unwrap(), vec![0; 4096]);
            let n = to.read(&mut head).unwrap();
            asked.fetch_add(1, Ordering::SeqCst);
            let head = String::from_utf8_lossy(&head[..n]).into_owned();
            let path = head.split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_string();
            let body = files.iter().find(|(name, _)| *name == path).map(|(_, raw)| raw.clone());
            let body = body.map(|raw| {
                if path == "list" { String::from_utf8(raw).unwrap().replace("HERE", &here).into() } else { raw }
            });
            let (code, body) = body.map_or((404, vec![]), |body| (200, body));
            let top = format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            drop(to.write_all(top.as_bytes()).and_then(|()| to.write_all(&body)));
        }
    });
    (at, count)
}
fn listed(version: &str, body: &str) -> String {
    let file = |end: &str| format!(r#"{{"name":"Ferry-{TARGET}.{end}","browser_download_url":"HERE/{end}"}}"#);
    let when = "2027-01-02T01:00:00Z";
    let (json, zip) = (file("json"), file("zip"));
    format!(r#"{{"tag_name":"v{version}","published_at":"{when}","body":"{body}","assets":[{json},{zip}]}}"#)
}
#[test]
fn only_a_newer_one_signed_by_the_right_key_is_taken_from_the_page() {
    let (zip, right, wrong) = (b"a zip".to_vec(), key(1), key(3));
    let ask = |version: &str, channel: Channel, by: &ferry_core::SecretKey, mine: &str, failed: &[String]| {
        let signed = promise(version, &zip, by).raw;
        let (at, _) = page(vec![("list", format!("[{}]", listed(version, "x")).into()), ("json", signed)]);
        let feed = Feed::new(&format!("{at}/list")).unwrap();
        let newest = feed.newest(channel, TARGET).unwrap()?;
        let want =
            Want { key: Some(right.public()), mine: Version::read(mine).unwrap(), channel, target: TARGET, failed };
        Some(feed.build(&newest, &want).map(|b| b.build.version).map_err(|e| e.to_string()))
    };
    assert_eq!(ask(NEW, Channel::Edge, &right, OLD, &[]), Some(Ok(NEW.into())));
    assert!(ask(NEW, Channel::Edge, &wrong, OLD, &[]).unwrap().unwrap_err().contains("isn’t signed by Ferry"));
    assert!(ask(OLD, Channel::Edge, &right, NEW, &[]).unwrap().unwrap_err().contains("isn’t newer"));
    assert!(ask(NEW, Channel::Edge, &right, OLD, &[NEW.into()]).unwrap().unwrap_err().contains("didn’t start"));
    assert_eq!(
        ask(NEW, Channel::Stable, &right, OLD, &[]),
        None,
        "there is no Stable, and Edge doesn't stand in for it"
    );
    assert_eq!(ask("0.1.0", Channel::Stable, &right, OLD, &[]), Some(Ok("0.1.0".into())));
}
#[test]
fn the_page_is_read_as_plain_words_and_never_leads_to_an_unsafe_place() {
    let (at, asked) = page(vec![("list", format!("[{}]", listed(NEW, "One\\u0007\\nTwo")).into())]);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    let feed = Feed::new(&format!("{at}/list")).unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 0, "nobody is asked until somebody wants to know");
    let newest = feed.newest(Channel::Edge, TARGET).unwrap().unwrap();
    assert_eq!((newest.version.as_str(), newest.notes.as_str()), (NEW, "One\nTwo"));
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    for odd in ["", "http://example.org/list", "file:///etc/hosts", "http://127.0.0.1.example.org/"] {
        assert!(Feed::new(odd).is_err(), "{odd}");
    }
    let (at, _) = page(vec![("list", b"nonsense".to_vec())]);
    assert!(Feed::new(&format!("{at}/list")).unwrap().newest(Channel::Edge, TARGET).is_err());
    assert!(Feed::new(&format!("{at}/none")).unwrap().newest(Channel::Edge, TARGET).is_err());
}
/// A page that answers at once, and then sends a byte now and then for ever.
fn trickle() -> String {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", door.local_addr().unwrap());
    thread::spawn(move || {
        for to in door.incoming() {
            thread::spawn(move || {
                let mut to = to.unwrap();
                assert!(to.read(&mut [0; 4096]).unwrap() > 0);
                let mut sent = to.write_all(b"HTTP/1.1 200 X\r\nContent-Length: 999999\r\n\r\n");
                while sent.is_ok() {
                    thread::sleep(Duration::from_millis(20));
                    sent = to.write_all(b" ");
                }
            });
        }
    });
    at
}
#[test]
fn a_download_that_never_ends_is_given_up_and_one_you_stop_stops() {
    let (lab, at) = (Lab::new(), trickle());
    let (place, zip) = lab.pair("works");
    let (right, files) = (key(1), listed(NEW, "x").replace("HERE", &at));
    let (here, _) = page(vec![("list", format!("[{files}]").into())]);
    let mut feed = Feed::new(&format!("{here}/list")).unwrap();
    let newest = feed.newest(Channel::Edge, TARGET).unwrap().unwrap();
    place.prepare().unwrap();
    let held = place.lock(Duration::ZERO).unwrap();
    let signed = promise(NEW, &zip, &right);
    let given_up = |feed: &Feed, says: &str| {
        let began = Instant::now();
        let why = take(&place, &signed, feed.zip(&newest).unwrap(), &held).unwrap_err();
        assert!(why.to_string().contains(says), "{why}");
        assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
        assert!(!place.beside().exists() && !place.dir.join("arriving").exists() && place.read().is_none());
    };
    feed.longest = [Duration::from_millis(500); 2];
    given_up(&feed, "too long");
    feed.longest = [Duration::from_secs(60); 2];
    let stop = Arc::clone(&feed.stop);
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(500));
        stop.store(true, Ordering::SeqCst);
    });
    given_up(&feed, "You stopped it");
    // A list that never ends is no different.
    let mut feed = Feed::new(&at).unwrap();
    feed.longest = [Duration::from_millis(500); 2];
    assert!(feed.newest(Channel::Edge, TARGET).unwrap_err().to_string().contains("too long"));
}
#[test]
fn the_app_can_stop_what_it_is_getting() {
    let lab = Lab::new();
    let (place, zip) = lab.pair("works");
    let (right, slow) = (key(1), format!("{}/zip", trickle()));
    let files = listed(NEW, "x").replace("HERE/zip", &slow);
    let signed = promise(NEW, &zip, &right).raw;
    let (at, _) = page(vec![("list", format!("[{files}]").into()), ("json", signed)]);
    for (name, says) in [("Key", right.public().to_string()), ("Feed", format!("{at}/list"))] {
        let list = place.app.join("Contents/Info.plist");
        run(Command::new("/usr/bin/plutil")
            .args(["-replace", &format!("FerryUpdate{name}"), "-string", &says])
            .arg(list));
    }
    run(Command::new("/usr/bin/codesign").args(["-fs", "-"]).arg(&place.app));
    lab::open(&place, "gets and stops").status().unwrap();
    assert_eq!(lab.trace()[1..], ["getting", "You stopped it. Nothing was changed"]);
    assert!(place.read().is_none() && !place.beside().exists() && !place.dir.join("arriving").exists());
}
#[test]
fn a_link_or_a_strangers_folder_in_the_way_is_refused() {
    let lab = Lab::new();
    let place = Place::new(Path::new(&lab.0.join("Ferry.app"))).unwrap();
    fs::create_dir(lab.0.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(lab.0.join("elsewhere"), &place.dir).unwrap();
    assert!(place.prepare().is_err() && place.lock(Duration::ZERO).is_none() && place.read().is_none());
}
