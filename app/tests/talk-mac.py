"""Two people, two homes and the real Mac app. One starts a community and the other joins it from a link, and they talk about a
chapter while the first app is open and while it's closed. A third, without the app, reports a comment. The first hides it,
the second appeals, and it's taken back. Then the first slows everybody down, and the second leaves, comes back and is taken
out. Everything's thrown away.
node app/build.mjs mac first, then: python3 app/tests/talk-mac.py [app] [folder to keep the pictures in]"""
import json, os, re, socket, subprocess, sys, tempfile, time
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = sys.argv[1] if len(sys.argv) > 1 else str(here / ".exact/build/macos/Ferry.app")
held = tempfile.TemporaryDirectory(); out = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else held.name
Path(out).mkdir(parents=True, exist_ok=True)
wren, ann, kit = look.Lab(app, {}), look.Lab(app, {}), look.Lab(app, {})
running = []

def start(lab, name, steps):
    args = [lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-appearance", "light", "--exact-settings-dir", tempfile.mkdtemp(dir=lab.dir.name),
        "--exact-probe", f"{out}/{name}.json", "--exact-snapshot-png", f"{out}/{name}.png", "--exact-exit-after-probe", "--exact-script", "resize:1120:800;wait:900;" + steps]
    run = subprocess.Popen(args, env=lab.env, stdout=subprocess.DEVNULL, stderr=open(f"{out}/{name}.log", "w")); running.append(run); return run
def told(name, run):
    code = run.wait(timeout=150); probe = Path(out, name + ".json")
    assert probe.exists(), (name, code, Path(out, name + ".log").read_text()[-800:])
    said = json.loads(probe.read_text())
    assert not said["script"]["missed"], (name, said["script"]["missed"], said["texts"])
    return said["texts"]
def until(what, ask, seconds=30):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if found := ask(): return found
        time.sleep(0.5)
    raise AssertionError("It never came: " + what)
def has(texts, *wanted):
    for w in wanted: assert any(w in t for t in texts), (w, texts)

def ask(lab, verb, *at):
    r = subprocess.run([look.BIN, verb, *at, lab.home + "/Comics", "--data", lab.data, "--json"], env=lab.env, text=True, capture_output=True)
    assert not r.returncode, (verb, r.stdout + r.stderr); return json.loads(r.stdout)
TITLE = "Night Ferry"
def shared():
    """Wren has a series Ann doesn't, and Ann copies it, as a friend would. Only then do they hold the same signed chapter."""
    for page in range(1, 4):
        to = Path(wren.home, "Comics", TITLE, "Chapter 1"); to.mkdir(parents=True, exist_ok=True); (to / f"{page}.png").write_bytes(look.picture(f"{TITLE}{page}", 120, 176))
    wren.cli("look")
    told = Path(wren.dir.name, "share.txt")
    with open(told, "w") as f: share = subprocess.Popen([look.BIN, "share", wren.home + "/Comics", "--port", "0", "--data", wren.data], env=wren.env, stdout=f, stderr=f)
    running.append(share)
    port = until("the share", lambda: (m := re.search(r"http://127\.0\.0\.1:(\d+)/[0-9a-f]{32}/", told.read_text())) and m[1])
    ann.cli("copy", wren.cli("invite", "Ann", "--at", f"127.0.0.1:{port}")["link"])
    share.terminate(); share.wait()
def find(lab): return next(s["id"] for s in lab.cli("series")["series"] if s["title"] == TITLE)
release = lambda lab: lab.cli("shelf", "--series", find(lab))["works"][0]["release"]
mine = lambda lab: lab.cli("communities")["communities"]
said = lambda lab, key: ask(lab, "comments", key, release(lab))["comments"]
menu = "press:other;wait:400;press:clubs-open;wait:900;"
# The probe gives up when a call is still out 5 seconds after a step, and asking the other Ferry for news can take up to 30. The
# window isn't held up by it. So what follows this waits for what the call brings, and not for a time.
def talk(lab): return f"wait-for:series-{find(lab)}:4000;press:series-{find(lab)};wait-for:reader-links:6000;wait:900;press:reader-links;wait:500;press:reader-discuss;"
say = lambda words: f"type:club-say:{words};wait:300;press:club-send;wait:3000;"
try:
    shared(); assert release(wren) == release(ann), "the two homes need the same copy"
    host = start(wren, "start", menu + "press:club-start;wait:600;type:club-name:Night readers;type:club-as:Wren;wait:300;press:club-make;wait-for:club-guest:5000;wait:900;type:club-guest:Jay;wait:300;press:club-invite;wait-for:ticket:5000;wait:22000")
    key = until("the community", lambda: next((c["community"] for c in mine(wren)), None))
    until("its door", lambda: ask(wren, "community-members", key)["members"])
    # A firewall may keep a throwaway app off the network, so they meet on this computer.
    near = lambda link: re.sub(r"//[^/]*:", "//127.0.0.1:", link)
    link = near(ask(wren, "community-invite", key, "Ann")["link"])
    door = int(re.search(r"127\.0\.0\.1:(\d+)", link)[1])
    def door_open():
        with socket.socket() as s: return s.connect_ex(("127.0.0.1", door)) == 0
    joined = told("join", start(ann, "join", menu + f"press:club-join;wait:600;type:club-link:{link};wait:300;press:club-find;wait-for:club-invitation:8000;wait:300;type:club-as:Ann;wait:300;press:club-enter;wait-for:club-state:8000;wait:900"))
    has(joined, "Night readers", "Others see you as Ann")
    print("ok  one starts it, and the other joins from a link")
    has(told("say", start(ann, "say", talk(ann) + "wait-for:club-say:5000;" + say("What a first page"))), "What a first page")
    until("what Ann said, covered", lambda: ask(wren, "comments", key, release(wren)).get("covered"))
    wren.cli("read", release(wren), "--page", "1")  # a comment about a page waits until you've read that far
    first = until("what Ann said", lambda: said(wren, key))[0]["id"]
    print("ok  what's said there reaches the one who started it")
    told("start", host)
    away = told("away", start(ann, "away", talk(ann) + "wait-for:club-away:9000;" + say("Are you there?")))
    has(away, "Are you there?", "Sends when")
    assert len(said(wren, key)) == 1
    print("ok  with the first app closed, it waits and says so")
    back = told("answer", start(wren, "answer", talk(wren) + f"wait-for:said-{first}:6000;press:said-like-{first};wait:900;press:said-reply-{first};wait:400;" + say("Isn’t it")))
    has(back, "What a first page", "Isn’t it")
    # The first app keeps the discussion open. It learns of the report there, hides the comment, and learns of the appeal there too.
    host = start(wren, "hide", talk(wren) + f"wait-for:club-asks:60000;press:club-asks;wait-for:report-hide-{first}:9000;wait:600;press:report-hide-{first};wait-for:care-why:5000;type:care-why:It gives too much away;wait:300;press:care-go;wait-for:did-{first}:9000;wait:600;press:step-back;wait-for:club-list:5000;wait-for:club-asks:60000;wait:600")
    until("the door again", door_open)
    reply = next(c["id"] for c in said(wren, key) if c["id"] != first)
    again = told("again", start(ann, "again", talk(ann) + f"wait-for:said-{reply}:20000;wait:3000"))
    has(again, "What a first page", "Isn’t it", "Are you there?"); assert not any("Sends when" in t for t in again), again
    assert len(said(wren, key)) == 3
    print("ok  once it's open again, what waited arrives and so does the answer")
    ask(kit, "community-join", near(ask(wren, "community-invite", key, "Kit")["link"]), "Kit"); kit.cli("community-sync")
    ask(kit, "community-report", key, first, "Spoils the end"); kit.cli("community-sync")
    hidden = until("the comment hidden", lambda: next((d for d in ask(wren, "community-log", key)["log"] if d["action"] == "hide"), None), 60)["id"]
    asked = told("appeal", start(ann, "appeal", talk(ann) + f"wait-for:club-hidden:30000;press:club-hidden;wait-for:log-appeal-{hidden}:9000;wait:600;press:log-appeal-{hidden};wait-for:care-why:5000;type:care-why:It only says it’s good;wait:300;press:care-go;wait-for:log-plea-{hidden}:9000;wait:2000"))
    has(asked, "It gives too much away"); assert not any("Kit" in t for t in asked), asked
    told("hide", host)
    print("ok  a report reaches the first app, which hides the comment, and its writer sees why and appeals")
    # Kit's next report is how this tells the first app to go on.
    ann_id = next(m["id"] for m in ask(wren, "community-members", key)["members"] if m["name"] == "Ann")
    host = start(wren, "back", menu + f"wait-for:club-{key}:4000;press:club-{key};wait-for:club-reports:9000;wait:300;press:club-reports;wait-for:plea-undo-{hidden}:9000;wait:600;press:plea-undo-{hidden};wait-for:did-{hidden}:9000;press:step-back;wait-for:club-pace:5000;wait:600;press:club-pace-slow;wait:2500;press:close;wait:900;" + talk(wren) + f"wait:30000;wait-for:club-asks:60000;press:club-people;wait-for:club-pace-slow:9000;wait-for:member-remove-Ann:9000;press:member-remove-Ann;wait-for:care-go:5000;wait:300;press:care-go;wait-for:did-{ann_id}:9000;wait:20000")
    until("the slower pace", lambda: any(d["action"] == "rules" for d in ask(wren, "community-log", key)["log"]), 60)
    slow = told("slow", start(ann, "slow", talk(ann) + f"wait-for:said-{first}:20000;" + say("One more thing") + say("And another")))
    has(slow, "What a first page", "And another")
    heard = [c["say"] for c in said(wren, key)]; assert "What a first page" in heard and "And another" not in heard, heard
    assert kit.cli("community-sync") and next(r for r in ask(kit, "community-reports", key)["mine"] if r["of"] == first)["state"] != "hidden"
    assert not ask(wren, "community-reports", key)["reports"], "showing it again answers the report too"
    print("ok  the comment's taken back, and with everybody slowed down the next one waits")
    went = told("leave", start(ann, "leave", menu + f"wait-for:club-{key}:4000;press:club-{key};wait-for:club-part:5000;wait:600;press:club-part;wait-for:club-sure:3000;press:club-part;wait:2500"))
    assert not any("Night readers" in t for t in went), went; assert not mine(ann)
    assert [c["say"] for c in said(wren, key)] == heard
    # The first app isn't told, so they're still on its list, and the same link still works.
    ask(ann, "community-join", link, "Ann"); assert [c["community"] for c in mine(ann)] == [key]
    print("ok  somebody who leaves has it off their list, what they said stays, and the same link lets them back in")
    ask(kit, "community-report", key, reply, "Just a knock on the door"); kit.cli("community-sync")
    until("Ann taken out", lambda: not any(m["name"] == "Ann" for m in ask(wren, "community-members", key)["members"]), 60)
    ended = told("out", start(ann, "out", talk(ann) + "wait-for:club-removed:20000;wait:600"))
    has(ended, "What a first page", "Ask them to think again")
    told("back", host)
    print("ok  somebody taken out is told so, can ask to come back, and keeps what they had")
finally:
    for r in running:
        if r.poll() is None: r.terminate()
    for r in running: r.wait()
    wren.close(); ann.close(); kit.close(); held.cleanup()
