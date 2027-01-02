"""Two people, two homes and the real Mac app. One starts a community and the other joins it from a link, they talk about a
chapter while the first app is open and while it's closed, and then the second is taken out. Everything's thrown away.
node app/build.mjs mac first, then: python3 app/tests/talk-mac.py [app] [folder to keep the pictures in]"""
import json, os, re, socket, subprocess, sys, tempfile, time
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = sys.argv[1] if len(sys.argv) > 1 else str(here / ".exact/build/macos/Ferry.app")
held = tempfile.TemporaryDirectory(); out = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else held.name
Path(out).mkdir(parents=True, exist_ok=True)
wren, ann = look.Lab(app, {}), look.Lab(app, {})
running = []

def start(lab, name, steps):
    args = [lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-appearance", "light", "--exact-settings-dir", tempfile.mkdtemp(dir=lab.dir.name),
        "--exact-probe", f"{out}/{name}.json", "--exact-snapshot-png", f"{out}/{name}.png", "--exact-exit-after-probe", "--exact-script", "resize:1120:800;wait:900;" + steps]
    run = subprocess.Popen(args, env=lab.env, stdout=subprocess.DEVNULL, stderr=open(f"{out}/{name}.log", "w")); running.append(run); return run
def told(name, run):
    code = run.wait(timeout=90); probe = Path(out, name + ".json")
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
def talk(lab): return f"wait-for:series-{find(lab)}:4000;press:series-{find(lab)};wait-for:reader-links:6000;wait:900;press:reader-links;wait:500;press:reader-discuss;wait:1200;"
say = lambda words: f"type:club-say:{words};wait:300;press:club-send;wait:3000;"
try:
    shared(); assert release(wren) == release(ann), "the two homes need the same copy"
    host = start(wren, "start", menu + "press:club-start;wait:600;type:club-name:Night readers;type:club-as:Wren;wait:300;press:club-make;wait-for:club-guest:5000;wait:900;type:club-guest:Jay;wait:300;press:club-invite;wait-for:ticket:5000;wait:22000")
    key = until("the community", lambda: next((c["community"] for c in mine(wren)), None))
    until("its door", lambda: ask(wren, "community-members", key)["members"])
    # A firewall may keep a throwaway app off the network, so they meet on this computer.
    link = re.sub(r"//[^/]*:", "//127.0.0.1:", ask(wren, "community-invite", key, "Ann")["link"])
    door = int(re.search(r"127\.0\.0\.1:(\d+)", link)[1])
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
    host = start(wren, "open", menu + f"wait-for:club-{key}:4000;press:club-{key};wait-for:member-remove-Ann:5000;wait:35000;press:member-remove-Ann;wait:500;press:member-remove-Ann;wait:12000")
    until("the door again", lambda: socket.socket().connect_ex(("127.0.0.1", door)) == 0)
    reply = next(c["id"] for c in said(wren, key) if c["id"] != first)
    again = told("again", start(ann, "again", talk(ann) + f"wait-for:said-{reply}:20000;wait:3000"))
    has(again, "What a first page", "Isn’t it", "Are you there?"); assert not any("Sends when" in t for t in again), again
    assert len(said(wren, key)) == 3
    print("ok  once it's open again, what waited arrives and so does the answer")
    until("Ann taken out", lambda: not any(m["name"] == "Ann" for m in ask(wren, "community-members", key)["members"]))
    ended = told("out", start(ann, "out", talk(ann) + "wait-for:club-ended:9000;wait:600"))
    has(ended, "What a first page")
    told("open", host)
    print("ok  somebody taken out is told it's over, and keeps what they had")
finally:
    for r in running:
        if r.poll() is None: r.terminate()
    for r in running: r.wait()
    wren.close(); ann.close(); held.cleanup()
