//! The way from a phone app into the engine. Words go in, and JSON comes out: the answer, or `{"error": "why"}`. Some errors have a `kind`, when the
//! app has something better to say or offer.
use ferry_engine::{R, disk, kind, private::Private, shelf::Shelf, spread::online};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char},
    panic::catch_unwind,
    path::PathBuf,
    slice,
    sync::{Mutex, PoisonError},
};

/// The app has one folder open at a time.
static OPEN: Mutex<Option<Private>> = Mutex::new(None);

fn open(folder: &str, home: &str, called: &str) -> R<Value> {
    Shelf::keep_open(true);
    let (folder, home) = (PathBuf::from(folder), disk::app_home(PathBuf::from(home))?);
    let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    disk::shut(&home);
    let same = open.take().filter(|mine| mine.is(&folder, &home));
    Ok(Value::String(open.insert(same.unwrap_or_else(|| Private::new(folder, home))).open(called)?))
}
fn act(name: &str, told: &str) -> R<Value> {
    if name == "pairs" {
        return online(told); // it only counts, so it never waits for a shelf
    }
    // The app itself isn't part of a shelf, and it has to be able to change one that won't open.
    #[cfg(target_os = "macos")]
    if let Some(said) = ferry_renew::ask(name, told) {
        return said;
    }
    // The lock is let go first, so a long copy doesn't stop anybody reading.
    let room = OPEN.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(Private::room);
    let room = room.ok_or("Nothing is open")?;
    // The app keeps a small file of its own there. On a Mac only the engine knows which folder that is.
    if name == "home" {
        return Ok(json!(room.home()));
    }
    if name == "checkpoint" {
        return room.checkpoint(told);
    }
    if name == "stats" {
        return room.stats(told);
    }
    if name == "finder-drop" {
        let (folder, pile, names): (PathBuf, String, Vec<String>) = serde_json::from_str(told)?;
        room.dropped(&folder, &pile, &names)?;
        return Ok(Value::Bool(true));
    }
    room.ask(name, &serde_json::from_str(told)?)
}

/// Nothing may crash through to the app, so a crash becomes an answer too.
fn answer(f: impl FnOnce() -> R<Value> + std::panic::UnwindSafe) -> *mut c_char {
    let said = match catch_unwind(f) {
        Ok(Ok(value)) => value,
        Ok(Err(why)) => match kind(&*why) {
            Some(kind) => json!({ "error": why.to_string(), "kind": kind }),
            None => json!({ "error": why.to_string() }),
        },
        Err(_) => json!({ "error": "Ferry crashed. Nothing in your folder was changed" }),
    };
    // JSON never holds a zero byte, so this can't be empty.
    CString::new(said.to_string()).unwrap_or_default().into_raw()
}
/// # Safety
/// `text` is null, or ends with a zero byte and outlives this call.
unsafe fn words(text: *const c_char) -> R<String> {
    if text.is_null() {
        return Err("nothing was said".into());
    }
    // SAFETY: it isn't null, and whoever called promised the rest.
    Ok(unsafe { CStr::from_ptr(text) }.to_str()?.to_string())
}

/// Opens a folder, and answers with where its pictures are. Do it again after adding files or waking up. What changed in
/// the folder is looked at afterwards: ask for `looking` to hear when that's over. `called` is this device's name, for your
/// others.
///
/// # Safety
/// All three are null, or end with a zero byte and outlive this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferry_open(folder: *const c_char, home: *const c_char, called: *const c_char) -> *mut c_char {
    // SAFETY: the caller promised it for all three.
    let (folder, home, called) = (unsafe { words(folder) }, unsafe { words(home) }, unsafe { words(called) });
    answer(std::panic::AssertUnwindSafe(|| open(&folder?, &home?, &called?)))
}
/// Does one action. `told` is a JSON object, such as `{"most": 50}`.
///
/// # Safety
/// Both are null, or end with a zero byte and outlive this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferry_ask(name: *const c_char, told: *const c_char) -> *mut c_char {
    answer(|| {
        if name.is_null() || told.is_null() {
            return Err("nothing was said".into());
        }
        // SAFETY: both strings are valid for this call. Borrow them so the
        // engine can check request sizes before allocating a copy.
        let name = unsafe { CStr::from_ptr(name) }.to_str()?;
        // SAFETY: the same lifetime and termination guarantee applies to told.
        let told = unsafe { CStr::from_ptr(told) }.to_str()?;
        act(name, told)
    })
}
/// Finds the panels on a page, first to read first. `gray` is one byte for each dot, 0 for black, a row at a time from the top.
/// The answer is `[[left, top, right, bottom], …]` in shares of the page, and `[]` means show all of it. It needs no open
/// folder, and can be asked from any thread.
///
/// # Safety
/// `gray` is null, or points at `width` × `height` bytes that nothing changes during this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferry_panels(
    gray: *const u8,
    width: usize,
    height: usize,
    right_to_left: bool,
) -> *mut c_char {
    answer(|| {
        let dots = width.checked_mul(height).filter(|&n| n > 0 && n <= isize::MAX as usize);
        let Some(dots) = dots.filter(|_| !gray.is_null()) else { return Err("there’s no page to look at".into()) };
        // SAFETY: it isn't null, the size fits, and whoever called promised the rest.
        let gray = unsafe { slice::from_raw_parts(gray, dots) };
        let found = ferry_panels::find(gray, width, height, right_to_left);
        Ok(found.sure().iter().map(|p| json!([p.left, p.top, p.right, p.bottom])).collect())
    })
}
/// Gives an answer back once it's been read.
///
/// # Safety
/// `answer` came from one of those above and hasn't been given back, or is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferry_free(answer: *mut c_char) {
    if !answer.is_null() {
        // SAFETY: it came from `into_raw`, once.
        drop(unsafe { CString::from_raw(answer) });
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // a crash in a test is a failed test
    use super::*;
    use ferry_engine::actions::{Asked, find};
    mod restore;

    fn say(open: bool, a: &str, b: &str) -> Value {
        let (a, b) = (CString::new(a).unwrap(), CString::new(b).unwrap());
        let (a, b, called) = (a.as_ptr(), b.as_ptr(), c"Phone".as_ptr());
        // SAFETY: all of them live until the end of this function.
        let ask = || unsafe { ferry_ask(a, b) };
        // SAFETY: the same.
        let got = if open { unsafe { ferry_open(a, b, called) } } else { ask() };
        // SAFETY: it's an answer that hasn't been given back.
        let text = unsafe { words(got) }.unwrap();
        // SAFETY: given back once.
        unsafe { ferry_free(got) };
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn a_page_goes_in_and_its_panels_come_out() {
        let (width, height) = (600usize, 900usize);
        // One wide panel over two, on white paper, with something drawn in each.
        let panels = [(30, 30, 570, 430), (30, 470, 285, 870), (315, 470, 570, 870)];
        let mut page = vec![255u8; width * height];
        for (left, top, right, bottom) in panels {
            for y in top..bottom {
                for x in left..right {
                    page[y * width + x] = if (x / 9 + y / 7) % 3 == 0 { 40 } else { 120 };
                }
            }
        }
        let ask = |gray: *const u8, width, height, right_to_left| {
            // SAFETY: it's null, or a page that lives until the end of this test.
            let got = unsafe { ferry_panels(gray, width, height, right_to_left) };
            // SAFETY: it's an answer that hasn't been given back.
            let text = unsafe { words(got) }.unwrap();
            // SAFETY: given back once.
            unsafe { ferry_free(got) };
            serde_json::from_str::<Value>(&text).unwrap()
        };
        let lefts = |found: &Value| {
            let all = found.as_array().unwrap().iter();
            all.map(|p| (p[0].as_f64().unwrap() * 600.0 / 50.0).round() as i32).collect::<Vec<_>>()
        };
        assert_eq!(lefts(&ask(page.as_ptr(), width, height, false)), [1, 1, 6]);
        assert_eq!(lefts(&ask(page.as_ptr(), width, height, true)), [1, 6, 1], "the other way round");
        page.fill(255);
        assert_eq!(ask(page.as_ptr(), width, height, false), json!([]), "a blank page is shown whole");
        assert!(ask(std::ptr::null(), width, height, false)["error"].is_string());
        assert!(ask(page.as_ptr(), 0, height, false)["error"].is_string());
        assert!(ask(page.as_ptr(), usize::MAX, 2, false)["error"].is_string());
    }

    #[test]
    fn an_app_can_open_a_folder_and_ask() {
        assert_eq!(say(false, "shelf", "{}")["error"], "Nothing is open");
        let dir = std::env::temp_dir().join(format!("ferry-door-{}", std::process::id()));
        let (folder, home) = (dir.join("comics"), dir.join("Library/Application Support/page.lastferry.app/ferry"));
        // A Mac app asks for its old folder, and is given the one it shares with the command line.
        let real = if cfg!(target_os = "macos") { dir.join("Library/Application Support/ferry") } else { home.clone() };
        let mut at = say(true, folder.to_str().unwrap(), home.to_str().unwrap());
        assert!(at.as_str().unwrap().starts_with("http://127.0.0.1:"));
        // It only gives the old door 200 ms to answer, and a busy computer can miss that now and then.
        let again = (0..5).any(|_| {
            let now = say(true, folder.to_str().unwrap(), home.to_str().unwrap());
            std::mem::replace(&mut at, now.clone()) == now
        });
        assert!(again, "the same door is still open");
        assert_eq!(say(false, "shelf", "{}")["works"], json!([]));
        assert_eq!(say(false, "home", "{}"), json!(real));
        // A file of the app's own in there changes nothing about which shelf opens next time.
        std::fs::write(real.join("online.json"), "{}").unwrap();
        say(true, folder.to_str().unwrap(), home.to_str().unwrap());
        assert_eq!(say(false, "home", "{}"), json!(real));
        assert!(say(false, "shelf", r#"{"folder": "/"}"#)["error"].is_string());
        assert!(say(false, "delete", "{}")["error"].is_string());
        assert!(say(false, "shelf", "nonsense")["error"].is_string());
        // What kind of trouble a server had comes along beside the words. Most errors have no kind.
        assert!(say(false, "delete", "{}")["kind"].is_null());
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let there = json!({ "address": format!("http://{}/opds", server.local_addr().unwrap()) });
        let busy = std::thread::spawn(move || {
            let mut to = server.accept().unwrap().0;
            let _ = std::io::Read::read(&mut to, &mut [0; 4096]);
            let busy = b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            std::io::Write::write_all(&mut to, busy).unwrap();
        });
        let said = say(false, "connect", &there.to_string());
        assert_eq!(said["kind"], "unreachable", "{said}");
        assert!(said["error"].as_str().unwrap().contains("503"), "{said}");
        busy.join().unwrap();

        // Window data stays behind the app bridge. Restoring never invokes a command.
        assert!(find("checkpoint").is_none());
        let window = |request: Value| say(false, "checkpoint", &request.to_string());
        let anchor = json!({"release":"a".repeat(64),"place":"3"});
        let draft = json!({"version":2,"primary":anchor,"intent":"draft","draft":"private text"});
        let result = window(json!({"op":"save","window":2,"revision":0,"record":draft}));
        assert_eq!(result["record"], draft);
        assert_eq!(result["available"], false);
        for _ in 0..2 {
            assert_eq!(window(json!({"op":"load","window":2})), result);
        }
        let preview = window(json!({"op":"preview","window":2,"revision":1,"recipient":"b".repeat(64)}));
        assert_eq!(preview, json!({"version":1,"recipient":"b".repeat(64),"primary":anchor}));
        assert!(window(json!({"op":"share","window":2}))["error"].is_string());
        assert_eq!(window(json!({"op":"discard","window":2,"revision":1}))["revision"], 2);
        assert!(
            window(json!({"op":"preview","window":2,"revision":1,"recipient":"b".repeat(64)}))["error"].is_string()
        );

        // How long you read for stays behind it too, so no agent, guest or command can ask.
        assert!(find("stats").is_none());
        let stats = |request: Value| say(false, "stats", &request.to_string());
        assert_eq!(stats(json!({"op":"look","day":"2026-03-02","over":"all"}))["on"], false);
        assert!(stats(json!({"op":"on","day":"2026-03-02"}))["error"].is_null());
        assert_eq!(stats(json!({"op":"look","day":"2026-03-02","over":"month"}))["since"], "2026-03-02");

        // Somebody else's shelf is copied while the app does other things. Nobody waits for it.
        let (theirs, key) = (dir.join("theirs/Blue Hour/Chapter 1"), dir.join("their-data"));
        std::fs::create_dir_all(&theirs).unwrap();
        for n in 1..=9u8 {
            let mut picture = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0".to_vec();
            picture.resize(50_000, n);
            std::fs::write(theirs.join(format!("{n}.png")), picture).unwrap();
        }
        let told = serde_json::from_str(r#"{"port": 0}"#).unwrap();
        let asked = Asked { folder: &dir.join("theirs"), home: &key, told: &told, say: &|_| {} };
        let page = find("share").unwrap().run(&asked).unwrap().data["page"].clone();
        let at = page.as_str().unwrap().split('/').nth(2);
        let told = json!({ "name": "Ann", "at": at });
        let asked = Asked { told: told.as_object().unwrap(), ..asked };
        let link = find("invite").unwrap().run(&asked).unwrap().data["link"].clone();
        let said = say(false, "copy", &json!({ "link": link }).to_string());
        assert_eq!((&said["queued"], &said["copied"]), (&json!(1), &json!(0)));
        let arrived = || say(false, "coming", "{}")["coming"] == json!([]);
        assert!((0..500).any(|_| arrived() || (std::thread::sleep(std::time::Duration::from_millis(20)), false).1));
        assert_eq!(say(false, "shelf", "{}")["works"][0]["pages"], 9);
        assert_eq!(say(false, "resume", "{}")["left"], 0);

        // The app bridge has one process-wide open shelf. Reuse this signed chapter.
        restore::review(&dir, link.as_str().unwrap().rsplit_once('#').unwrap().1);

        // A Finder drop can finish while another series is arriving. Only the chosen folder goes in.
        let id = say(false, "pile", r#"{"name":"Weekend"}"#)["pile"]["id"].clone();
        let dropped = folder.join("Weekend 2");
        std::fs::create_dir_all(&dropped).unwrap();
        std::fs::copy(theirs.join("1.png"), dropped.join("1.png")).unwrap();
        let wrong = json!([home, id, ["Weekend 2"]]);
        assert!(say(false, "finder-drop", &wrong.to_string())["error"].is_string());
        let files = json!([folder, id, ["Weekend 2"]]);
        assert_eq!(say(false, "finder-drop", &files.to_string()), true);
        let got = say(false, "piles", &json!({"id":id}).to_string());
        assert_eq!(got["pile"]["count"], 1);
        assert_eq!(got["pile"]["comics"][0]["title"], "Weekend 2");

        // SAFETY: null is allowed, and says so.
        let none = unsafe { ferry_ask(std::ptr::null(), std::ptr::null()) };
        // SAFETY: an answer, given back once.
        unsafe { ferry_free(none) };
        // The door stays open for as long as the app does, so it can still be writing while this tidies up.
        let gone = || std::fs::remove_dir_all(&dir).is_ok() || !dir.exists();
        assert!((0..100).any(|_| gone() || (std::thread::sleep(std::time::Duration::from_millis(20)), false).1));
    }
}
