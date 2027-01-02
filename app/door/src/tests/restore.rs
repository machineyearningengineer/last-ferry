//! A wake can happen on either side of a confirmation. It may restore the view only.
use super::{Value, json, say};
use std::{fs, io::ErrorKind, net::TcpListener, path::Path};

fn ask(name: &str, args: Value) -> Value {
    let answer = say(false, name, &args.to_string());
    assert!(answer.get("error").is_none(), "{name}: {}", answer["error"]);
    answer
}

fn observe() -> [Value; 8] {
    ["shelf", "reading", "marks", "coming", "guests", "shown", "sites", "forget-history"]
        .map(|name| ask(name, json!({})))
}

pub(super) fn review(dir: &Path, publisher: &str) {
    let release = ask("shelf", json!({}))["works"][0]["release"].clone();
    let chat = dir.join("discussion");
    fs::create_dir(&chat).unwrap();
    let group = ask("group", json!({"name":"Reading group"}))["group"].clone();
    let rules = |off| ask("rules", json!({"discussion":chat,"group":group,"preset":"normal","off":off}));
    let comment = json!({"group":group,"discussion":chat,"release":release,"name":"Ann","say":"On the crossing"});
    let read = |page| ask("read", json!({"release":release,"page":page}));
    let confirm = || ask("forget-history", json!({}))["confirm"].clone();
    read(2);
    let first = confirm();
    assert!(first.is_string());
    assert_eq!(rules(false)["off"], false);

    // A command-shaped draft is still text. The two links point only at a loopback
    // listener, so a stray attempt to copy or pair is visible even if refused.
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let suffix = format!("{}#{publisher}", "a".repeat(64));
    let at = listener.local_addr().unwrap();
    let probe = std::net::TcpStream::connect(at).unwrap();
    // This one waits. A connection can be made a moment before it's there to be taken.
    assert_eq!(listener.accept().unwrap().1, probe.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    drop(probe);
    let actions = json!({
        "comment":comment, "public":{}, "invite":{"name":"Ben","at":at.to_string()},
        "pair":{}, "share":{"port":0}, "remove":{"release":release},
        // No purchase endpoint exists. Only the rejection of this field is under test.
        "purchase":{},
        "copy":{"link":format!("ferry://{at}/?invite={suffix}")},
        "join":{"link":format!("ferry://{at}/?pair={suffix}")},
        "allow":{"site":"https://reader.example"}, "forget-history":{"confirm":first}
    });
    let record = json!({"version":2,"intent":"draft","draft":actions.to_string(),
        "primary":{"release":release,"place":"2"}});
    let saved = ask("checkpoint", json!({"op":"save","window":3,"revision":0,"record":record}));
    assert_eq!(saved, json!({"revision":1,"available":true,"record":record,"caption":"Blue Hour · Chapter 1"}));
    // Reopening shows the local title. Neither that title nor the draft travels with the page.
    let recipient = "b".repeat(64);
    let preview = ask("checkpoint", json!({"op":"preview","window":3,"revision":1,"recipient":recipient}));
    assert_eq!(preview, json!({"version":1,"recipient":recipient,"primary":record["primary"]}));
    let entries = || fs::read_dir(&chat).unwrap().count();
    let state = || (observe(), entries());
    let wake = || {
        let before = state();
        for _ in 0..3 {
            assert_eq!(ask("checkpoint", json!({"op":"load","window":3})), saved);
            assert_eq!(state(), before);
            assert!(!dir.join("data/ours").exists());
            assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
        }
    };
    wake();
    // An action cannot be attached to a wake, even with a current confirmation.
    let before = state();
    for (name, args) in actions.as_object().unwrap() {
        let request = json!({"op":"load","window":3,"action":name,"args":args});
        assert!(say(false, "checkpoint", &request.to_string())["error"].is_string());
        assert_eq!(state(), before);
    }
    assert_eq!(confirm(), first);
    // Permission and progress changed while the draft was put away.
    read(4);
    assert_eq!(rules(true)["off"], true);
    wake();
    let before = state();
    let stale = json!({"confirm":first});
    let refused = say(false, "forget-history", &stale.to_string());
    assert!(refused["error"].as_str().unwrap().contains("Preview again"));
    assert_eq!(say(false, "comment", &comment.to_string())["error"], "Comments are off");
    assert_eq!(state(), before);
    let fresh = confirm();
    assert!(fresh.is_string() && fresh != first);
    wake();
    assert_eq!(ask("forget-history", json!({"confirm":fresh}))["forgotten"], 1);
    assert_eq!(rules(false)["off"], false);
    let count = entries();
    assert!(ask("comment", comment)["id"].is_string());
    assert_eq!(entries(), count + 1);
    wake();
}
