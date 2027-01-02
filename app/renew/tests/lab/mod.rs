//! Small apps that are really signed and really run, in a folder of their own. The program in them is this test.
#![allow(dead_code, unreachable_pub)] // each test uses its own part of this
use ferry_core::{Print, SecretKey, list};
use ferry_renew::{Found, Opening, Place, about, take, whole};
use ferry_renewal::{Build, Version};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio, exit},
    sync::atomic::{AtomicU32, Ordering},
    thread::sleep,
    time::Duration,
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
pub fn app(at: &Path, version: &str, how: &str) {
    for dir in ["MacOS", "Resources"] {
        fs::create_dir_all(at.join("Contents").join(dir)).unwrap();
    }
    fs::copy(env::current_exe().unwrap(), at.join("Contents/MacOS/Ferry")).unwrap();
    fs::write(at.join("Contents/Resources/how"), how).unwrap();
    let says = [
        ("CFBundleIdentifier", "org.example.renew"),
        ("CFBundleExecutable", "Ferry"),
        ("CFBundlePackageType", "APPL"),
        ("FerryVersion", version),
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
pub fn promise(version: &str, zip: &[u8], key: &SecretKey) -> Build {
    Build {
        by: key.public(),
        channel: Version::read(version).unwrap().channel().to_string(),
        version: version.into(),
        target: ferry_renew::TARGET.into(),
        bytes: zip.len() as u64,
        print: Print::of(zip),
        notes: None,
    }
}
pub fn sealed(build: &Build, key: &SecretKey) -> Vec<u8> {
    list::seal(build, key).unwrap()
}
/// The next one, put beside this one.
pub fn staged(lab: &Lab, how: &str) -> Place {
    let (place, zip) = lab.pair(how);
    place.prepare().unwrap();
    take(&place, &promise(NEW, &zip, &key(1)), zip.as_slice(), &place.lock(Duration::ZERO).unwrap()).unwrap();
    place
}
pub fn version(app: &Path) -> String {
    assert!(whole(app), "{} isn't whole", app.display());
    about(app, "FerryVersion").unwrap()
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
    let does = if version == OLD { env::var(DOES).unwrap_or_default() } else { String::new() };
    let restart =
        || say(&format!("{:?}", ferry_renew::ask("update-restart", "{}").unwrap().map_err(|e| e.to_string())));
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
            sleep(Duration::from_millis(200));
            exit(0);
        }
        _ => {}
    }
    sleep(Duration::from_secs(2));
    exit(0);
}
