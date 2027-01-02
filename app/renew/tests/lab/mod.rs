//! Small apps that are really signed and really run, in a folder of their own. The program in them is this test.
#![allow(dead_code, unreachable_pub)] // each test uses its own part of this
use ferry_core::{Print, SecretKey, list};
use ferry_renew::{Found, Opening, Place, Promise, about, seal, take, whole};
use ferry_renewal::{Build, Channel, Version};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio, exit},
    sync::atomic::{AtomicU32, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

pub const OLD: &str = "0.1.0-edge.202701010100.g1111111";
pub const NEW: &str = "0.1.0-edge.202701020100.g2222222";
/// A folder that's gone again afterwards.
pub struct Lab(pub PathBuf);
impl Lab {
    pub fn new() -> Lab {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!("ferry-renew-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let dir = env::temp_dir().canonicalize().unwrap().join(name);
        fs::create_dir(&dir).unwrap();
        Lab(dir)
    }
    /// Ferry in this folder, and a ZIP of the next one.
    pub fn pair(&self, how: &str) -> (Place, Vec<u8>) {
        app(&self.0.join("Ferry.app"), OLD, "works");
        self.choose("edge");
        (Place::new(&self.0.join("Ferry.app")).unwrap(), self.zip(NEW, how))
    }
    pub fn zip(&self, version: &str, how: &str) -> Vec<u8> {
        let (made, zip) = (self.0.join("made/Ferry.app"), self.0.join("made.zip"));
        app(&made, version, how);
        run(Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent"]).arg(&made).arg(&zip));
        fs::remove_dir_all(self.0.join("made")).unwrap();
        let raw = fs::read(&zip).unwrap();
        fs::remove_file(zip).unwrap();
        raw
    }
    /// Where the stand-ins say Ferry's own things are, and the channel that was chosen there.
    pub fn choose(&self, channel: &str) {
        fs::write(self.0.join("own.channel"), channel).unwrap();
    }
    /// Which apps were opened, in order.
    pub fn trace(&self) -> Vec<String> {
        fs::read_to_string(self.0.join("trace")).unwrap_or_default().lines().map(String::from).collect()
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}
pub fn run(what: &mut Command) {
    let done = what.output().unwrap();
    assert!(done.status.success(), "{what:?}: {}", String::from_utf8_lossy(&done.stderr));
}
/// Made by whoever has the first key.
pub fn app(at: &Path, version: &str, how: &str) {
    app_with(at, version, how, Some(&key(1)));
}
pub fn app_with(at: &Path, version: &str, how: &str, by: Option<&SecretKey>) {
    for dir in ["MacOS", "Resources"] {
        fs::create_dir_all(at.join("Contents").join(dir)).unwrap();
    }
    fs::copy(env::current_exe().unwrap(), at.join("Contents/MacOS/Ferry")).unwrap();
    fs::write(at.join("Contents/Resources/how"), how).unwrap();
    let by = by.map(|key| key.public().to_string()).unwrap_or_default();
    let says = [
        ("CFBundleIdentifier", "org.example.renew"),
        ("CFBundleExecutable", "Ferry"),
        ("CFBundlePackageType", "APPL"),
        ("FerryVersion", version),
        ("FerryUpdateKey", &by),
    ];
    let says: String = says.iter().map(|(k, v)| format!("<key>{k}</key><string>{v}</string>")).collect();
    let list = format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict>{says}</dict></plist>");
    fs::write(at.join("Contents/Info.plist"), list).unwrap();
    fs::create_dir_all(at.join("Contents/Helpers")).unwrap();
    let keeper = at.join("Contents/Helpers/ferry-keeper");
    fs::copy(env!("CARGO_BIN_EXE_ferry-keeper"), &keeper).unwrap();
    run(Command::new("/usr/bin/codesign").args(["-fs", "-"]).arg(keeper));
    run(Command::new("/usr/bin/codesign").args(["-fs", "-"]).arg(at));
}
pub fn key(n: u8) -> SecretKey {
    SecretKey::from_bytes([[n; 32], [n + 1; 32]])
}
/// What the owner of this key says about a ZIP, and the app in it if there's one.
pub fn promise(version: &str, zip: &[u8], key: &SecretKey) -> Promise {
    let lab = Lab::new();
    let (file, out) = (lab.0.join("zip"), lab.0.join("out"));
    fs::write(&file, zip).unwrap();
    drop(Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(file).arg(&out).output().unwrap());
    let app = seal(&out.join("Ferry.app")).map_or_else(|| "0".repeat(40), |seal| seal.print);
    about_app(version, app, zip, key)
}
/// The same about an app that's known by its print.
pub fn about_app(version: &str, app: String, zip: &[u8], key: &SecretKey) -> Promise {
    let build = Build {
        by: key.public(),
        channel: Version::read(version).unwrap().channel().to_string(),
        version: version.into(),
        target: ferry_renew::TARGET.into(),
        bytes: zip.len() as u64,
        print: Print::of(zip),
        app,
        notes: None,
    };
    let raw = list::seal(&build, key).unwrap();
    Promise { build, raw }
}
/// Ferry, and a newer one that was fetched and is waiting.
pub fn staged(lab: &Lab, how: &str) -> Place {
    let (place, zip) = lab.pair(how);
    place.prepare().unwrap();
    take(&place, &promise(NEW, &zip, &key(1)), zip.as_slice(), &place.lock(Duration::ZERO).unwrap()).unwrap();
    place
}
pub fn keep(place: &Place, patience: u64) {
    steps(place, patience, |_| {});
}
/// The same, and what it did on the way.
pub fn steps(place: &Place, patience: u64, mut see: impl FnMut(&str)) -> Vec<String> {
    let mut all = vec![];
    let held = place.lock(Duration::from_secs(5)).unwrap();
    let mut step = |step: &str| {
        all.push(step.to_string());
        see(step);
    };
    place.keep(held, &opening(patience), &mut step).unwrap();
    all
}
pub fn until(what: &str, mut yes: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(90);
    while !yes() {
        assert!(Instant::now() < end, "waited too long for {what}");
        sleep(Duration::from_millis(50));
    }
}
pub fn version(app: &Path) -> String {
    assert!(whole(app), "{} isn't whole", app.display());
    about(app, "FerryVersion").unwrap()
}
/// The old one's line can take a moment to be written after it's opened.
pub fn ends_with_old(lab: &Lab) {
    until("the old one", || lab.trace().last().is_some_and(|who| who == "old"));
}
/// Changes one file, as a bad disk or a stray program might.
pub fn damage(app: &Path) {
    fs::write(app.join("Contents/Resources/how"), "something else").unwrap();
}
/// What the old one does when it's opened by hand, if that's more than working.
pub const DOES: &str = "FERRY_RENEW_DOES";
/// Opens a stand-in the way a person would.
pub fn open(place: &Place, does: &str) -> Command {
    let mut app = Command::new(place.app.join("Contents/MacOS/Ferry"));
    app.args(opening(0).args).env(DOES, does).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    app
}
/// How the stand-ins are opened: as this test, asked to run only `a_stand_in`. The last word keeps the real helper from
/// bringing anything to the front.
pub fn opening(patience: u64) -> Opening {
    Opening {
        program: "Contents/MacOS/Ferry".into(),
        channel: Some(Channel::Edge),
        args: ["a_stand_in", "--exact", "--nocapture", "--", "--exact-background"].map(Into::into).into(),
        patience: Duration::from_millis(patience),
        settle: Duration::from_millis(500),
    }
}
/// What a stand-in does when it's opened. It behaves the way the file inside it says.
pub fn act() {
    let Ok(place) = Place::mine() else { return };
    let (how, lab) =
        (fs::read_to_string(place.app.join("Contents/Resources/how")).unwrap(), place.app.parent().unwrap());
    let version = about(&place.app, "FerryVersion").unwrap();
    let say = |what: &str| {
        let mut file = fs::OpenOptions::new().create(true).append(true).open(lab.join("trace")).ok();
        drop(file.as_mut().map(|file| std::io::Write::write_all(file, format!("{what}\n").as_bytes())));
    };
    say(if version == OLD { "old" } else { "new" });
    // A helper hands this on to the new one, which has nothing to ask for.
    let does = env::var(DOES).ok().filter(|does| version == OLD || does == "stays").unwrap_or_default();
    let restart =
        || say(&format!("{:?}", ferry_renew::ask("update-restart", "{}").unwrap().map_err(|e| e.to_string())));
    if does.starts_with("asks") || does == "gets and stops" {
        let own = serde_json::json!({ "note": lab.join("own") }).to_string();
        ferry_renew::ask("update-begin", &own).unwrap().unwrap();
    }
    match does.as_str() {
        "stays" => return sleep(Duration::from_secs(60)),
        "asks" => return restart(),
        "asks twice" => {
            restart();
            restart();
            sleep(Duration::from_secs(6));
            return say("closes");
        }
        "gets and stops" => {
            let getting = std::thread::spawn(|| ferry_renew::ask("update-take", r#"{"channel":"edge"}"#).unwrap());
            sleep(Duration::from_secs(3));
            say(if getting.is_finished() { "ended by itself" } else { "getting" });
            ferry_renew::ask("update-stop", "{}").unwrap().unwrap();
            return say(&getting.join().unwrap().unwrap_err().to_string());
        }
        _ => {}
    }
    match how.as_str() {
        "crashes" => std::process::abort(),
        "is asked to stop" => {
            run(Command::new("/bin/kill").arg(std::process::id().to_string()));
            sleep(Duration::from_secs(30));
        }
        // Somebody else had this number before, and said they'd started.
        "hangs as somebody who worked" => {
            for word in ["begun", "started"] {
                fs::write(place.dir.join(format!("{word}.{}", std::process::id())), "").unwrap();
            }
            sleep(Duration::from_secs(30));
        }
        _ => {}
    }
    if place.begin().unwrap() == Found::Leave {
        say("leave");
        exit(0);
    }
    match how.as_str() {
        "hangs" => sleep(Duration::from_secs(30)),
        "quits" => {
            drop(ferry_renew::ask("update-quit", "{}"));
            exit(0);
        }
        _ => place.ready().unwrap(),
    }
    match how.as_str() {
        "dies" => std::process::abort(),
        "works and quits" => {
            until("somebody to quit it", || lab.join("quit").exists());
            exit(0);
        }
        _ => {}
    }
    sleep(Duration::from_secs(2));
    exit(0);
}
