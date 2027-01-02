"""Two real copies of the Mac app change places, and a bad one makes way for the one before it. swap.py [APP]
node app/build.mjs mac and cargo build --release -p ferry first. All of it happens in a home that's thrown away."""
import hashlib, http.server, json, os, plistlib, shutil, signal, sqlite3, subprocess, sys, tempfile, threading, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else here / ".exact/build/macos/Ferry.app")
OLD, NEW = "0.1.0-edge.202701010100.g1111111", "0.1.0-edge.202701020100.g2222222"
OFFER = os.environ.get("OFFER", str(here.parent / "target/debug/examples/offer"))
# The helper, but it writes down that it would bring Ferry to the front, and nobody loses their screen to a test.
KEEPER = str(Path(OFFER).with_name("keeper"))

def sh(*x): return subprocess.run(list(map(str, x)), check=True, capture_output=True, text=True).stdout
def says(at, key): return plistlib.load(open(f"{at}/Contents/Info.plist", "rb"))[key]
def until(what, yes, seconds=60):
    end = time.time() + seconds
    while time.time() < end:
        if yes(): return
        time.sleep(.1)
    raise AssertionError("waited too long: " + what)

class Swap:
    def __init__(self, name):
        self.name, self.lab, self.ran = name, look.Lab(app, {}), []
        self.dir, self.app = Path(self.lab.dir.name).resolve(), self.lab.app
        self.beside = Path(self.app).parent / ".Look.app.update"
        self.says = self.dir / "says"; self.lab.env["KEEPER_SAYS"] = str(self.says)
        keeper = f"{self.app}/Contents/Helpers/ferry-keeper"
        shutil.copy(KEEPER, keeper); sh("codesign", "-fs", "-", keeper)
        sh("plutil", "-replace", "FerryUpdateKey", "-string", sh(OFFER, "key").strip(), f"{self.app}/Contents/Info.plist")
        self.stamp(self.app, OLD)
        north = self.lab.series["Northbound"]
        self.first = self.lab.cli("shelf", "--series", north)["works"][0]["release"]
        self.lab.cli("read", self.first, "--page", "2")
        self.lab.cli("mark", self.first, "--page", "2")
        self.lab.cli("note", self.first, "--page", "3", "--note", "Look at the lamp again")
        self.draft()
        self.settings = tempfile.mkdtemp(dir=self.dir)
        chosen = Path(self.lab.home, "Library/Application Support/page.lastferry.app/ferry-update.channel")
        chosen.parent.mkdir(parents=True, exist_ok=True); chosen.write_text("edge")
    def kept(self):
        """Where Ferry keeps what's yours, and the drafts in it."""
        for f in Path(self.lab.data).iterdir():
            if f.is_file() and f.read_bytes()[:15] == b"SQLite format 3":
                db = sqlite3.connect(f, timeout=20)
                if db.execute("select 1 from sqlite_master where name='checkpoint'").fetchone(): return db
                db.close()
        raise AssertionError("nowhere to keep a draft")
    def draft(self):
        """Something half written in a window. Only an app can start one, so it's put where the app would."""
        db, (shelf,) = self.kept(), {f.name.split("-")[0] for f in Path(self.lab.data).glob("*-*.db")}
        words = {"version": 2, "primary": {"release": self.first, "place": "2"}, "intent": "draft", "draft": "Half a thought"}
        with db: db.execute("insert into checkpoint values(?, 1, 1, ?, null)", (shelf, json.dumps(words, separators=(",", ":")).encode()))
        db.close()
    def drafts(self):
        db = self.kept(); found = db.execute("select shelf, window, revision, record from checkpoint").fetchall(); db.close()
        return [(a, b, c, json.loads(d)) for a, b, c, d in found]
    def stamp(self, at, version):
        sh("plutil", "-replace", "FerryVersion", "-string", version, f"{at}/Contents/Info.plist")
        sh("codesign", "-fs", "-", at)
    def next(self, change):
        """A newer version, put beside the one that's open."""
        self.pack(change); sh(OFFER, "stage", self.app, NEW, self.dir / "next.zip")
    def pack(self, change):
        """The same app as a newer version, changed and packed."""
        made = self.dir / "made/Look.app"
        sh("ditto", self.app, made)
        change(made)
        self.stamp(made, NEW)
        sh("ditto", "-c", "-k", "--keepParent", made, self.dir / "next.zip")
        shutil.rmtree(made.parent)
    def start(self, name, steps, leaves=True):
        out = self.dir / f"{name}.json"
        p = subprocess.Popen([self.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-settings-dir", self.settings, "--exact-probe", str(out), *(["--exact-exit-after-probe"] if leaves else []),
            "--exact-snapshot-png", str(self.dir / f"{name}.png"), "--exact-script", "resize:1120:800;wait:1500;" + steps], env=self.lab.env, stdout=subprocess.DEVNULL, stderr=open(self.dir / f"{name}.err", "wb"))
        self.ran.append(p)
        return p, out
    def yesterday(self):
        """Moves every time the app remembers back by a little over a day."""
        times = [f for f in Path(self.settings).iterdir() if f.is_file() and f.stat().st_size == 13 and f.read_bytes().isdigit()]
        assert times, "it doesn't remember when it asked"
        for f in times: f.write_text(str(int(f.read_text()) - 90_000_000))
    def story(self): return json.loads((self.beside / "journal.json").read_text())
    def yours(self):
        """Everything of yours, as the app sees it and as it is on the disk."""
        tree = {str(f.relative_to(self.lab.home)): hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(Path(self.lab.home, "Comics").rglob("*")) if f.is_file()}
        keys = {f.name: hashlib.sha256(f.read_bytes()).hexdigest() for f in Path(self.lab.data).iterdir() if f.is_file() and "key" in f.name}
        assert tree and keys, "there's nothing to compare"
        north = self.lab.series["Northbound"]
        ask = lambda verb: json.loads(subprocess.run([look.BIN, verb, self.lab.home + "/Comics", "--data", self.lab.data, "--json"], env=self.lab.env, check=True, capture_output=True, text=True).stdout)
        notes, stars, drafts = ask("notes"), ask("marks"), self.drafts()
        assert "Look at the lamp again" in json.dumps(notes) and self.first in json.dumps(stars) and drafts, "there's nothing of yours to compare"
        return dict(tree=tree, keys=keys, shelf=self.lab.cli("shelf", "--series", north), notes=notes, stars=stars, drafts=drafts)
    def mine(self):
        """Programs started from this copy, or working on it. Nobody else's can have its path."""
        found = []
        for line in subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines():
            pid, command = line.strip().split(" ", 1)
            if f"{self.dir}/" in command: found.append((int(pid), command.strip()))
        return found
    def open(self): return [pid for pid, c in self.mine() if c.startswith(self.app + "/Contents/MacOS/")]
    def fronts(self): return self.says.read_text().split() if self.says.exists() else []
    def helper_gone(self): return not any("ferry-keeper" in c for _, c in self.mine())
    def close(self):
        for pid, _ in self.mine():
            try: os.kill(pid, signal.SIGKILL)
            except ProcessLookupError: pass
        for p in self.ran: p.wait(10)
        self.lab.close()

def leave(pid):
    """Ferry hears this and quits the way it does for ⌘Q. Nothing comes to the front for it."""
    os.kill(pid, signal.SIGTERM)

def script(at, text):
    program = at / "Contents/MacOS/Ferry"
    program.write_text("#!/bin/sh\n" + text + "\n"); program.chmod(0o755)
def restart(s):
    """Opens the old one, which offers the new one, and says yes."""
    p, _ = s.start("old", "wait-for:notice-do:20000;wait:400;press:notice-do;wait:30000")
    p.wait(60)

def good(s):
    before = s.yours(); s.next(lambda at: None)
    assert says(s.app, "FerryVersion") == OLD, "it changed before anybody said so"
    restart(s)
    until("the new one to settle", lambda: s.story()["phase"] == "good", 90)
    assert says(s.app, "FerryVersion") == NEW and says(s.beside / "other", "FerryVersion") == OLD
    sh("codesign", "--verify", "--deep", "--strict", s.app)
    assert s.fronts() == ["Front"], s.fronts()
    return before
def quit_soon(s):
    """It opened, you looked, and you closed it. It stays closed."""
    before = s.yours(); s.next(lambda at: None)
    restart(s)
    until("its window", s.fronts, 90)
    new = s.open(); assert len(new) == 1, new
    leave(new[0]); until("it to close", lambda: not s.open(), 20)
    until("the helper", s.helper_gone, 20)
    time.sleep(1)
    assert s.story()["phase"] == "good" and says(s.app, "FerryVersion") == NEW, s.story()
    assert s.fronts() == ["Front"] and not s.open(), "it came back after you quit"
    return before
def quit_early(s):
    """Three times, before there's a window and with no helper to see it. That's you, not the new version."""
    before = s.yours(); s.next(lambda at: None); swapped(s, tries=1)
    early = 0
    for _ in range(12):
        p, _ = s.start("early", "wait:30000")
        until("it to start", lambda: s.story()["tries"] == 2, 30)
        leave(p.pid); p.wait(30); story = s.story()
        if story["phase"] == "good":
            # Its window was quicker than this. That wasn't early, so it says nothing, and the next one starts from the same place.
            story.update(phase="trying", tries=1); (s.beside / "journal.json").write_text(json.dumps(story)); continue
        assert story["phase"] == "trying" and story["tries"] == 1, story
        early += 1
        if early == 3: break
    assert early == 3, f"only {early} were early enough"
    return before
def crash(s):
    before = s.yours(); s.next(lambda at: script(at, 'kill -ABRT $$'))
    restart(s); back(s); return before
def hang(s):
    """Nobody waits two minutes for a window. Force Quit is a SIGKILL."""
    before = s.yours(); s.next(lambda at: script(at, 'exec /bin/sleep 300'))
    restart(s)
    for _ in range(2):
        until("the stuck one", lambda: s.story()["phase"] == "trying" and stuck(s))
        for pid in stuck(s): os.kill(pid, signal.SIGKILL)
        time.sleep(.5)
    back(s); return before
def stuck(s):
    """The helper's only child."""
    keeper = [pid for pid, c in s.mine() if "ferry-keeper" in c]
    kids = subprocess.run(["pgrep", "-P", str(keeper[0])], capture_output=True, text=True).stdout.split() if keeper else []
    return [int(k) for k in kids if "sleep 300" in subprocess.run(["ps", "-o", "command=", "-p", k], capture_output=True, text=True).stdout]
def back(s):
    until("the old one to come back", lambda: s.story()["phase"] == "returned" and s.helper_gone())
    assert says(s.app, "FerryVersion") == OLD and s.story()["failed"] == [NEW] and not s.story()["told"]
    sh("codesign", "--verify", "--deep", "--strict", s.app)
def swapped(s, tries):
    """As if the power went just after they changed places."""
    other, story = s.beside / "other", s.story()
    os.rename(s.app, s.dir / "x"); os.rename(other, s.app); os.rename(s.dir / "x", other)
    story.update(phase="trying", tries=tries); (s.beside / "journal.json").write_text(json.dumps(story))
def lost_helper(s):
    """The power goes just after they change places, and the new one never gets a window. Opening it by hand twice is enough."""
    before = s.yours(); s.next(lambda at: None); swapped(s, tries=2)
    p, _ = s.start("by-hand", "wait:30000")
    assert p.wait(30) == 0, "it should have closed by itself"
    back(s); return before

class Page:
    """A page of versions on this computer, with one on it. It remembers what it was asked for."""
    def __init__(self, s):
        self.asked, files, page = [], {}, self
        class Answers(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a): pass
            def do_GET(self):
                page.asked.append(self.path); body = files.get(self.path)
                self.send_response(200 if body else 404); self.send_header("Content-Length", str(len(body or b""))); self.end_headers()
                try: self.wfile.write(body or b"")
                except ConnectionError: pass
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Answers); at = f"http://127.0.0.1:{self.server.server_port}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        for key, value in {"Key": sh(OFFER, "key").strip(), "Feed": at + "/list"}.items(): sh("plutil", "-replace", "FerryUpdate" + key, "-string", value, f"{s.app}/Contents/Info.plist")
        s.stamp(s.app, OLD)
        s.pack(lambda at: None)
        zip = s.dir / "next.zip"; files["/zip"] = zip.read_bytes()
        files["/json"] = subprocess.run([OFFER, "sign", NEW, zip], check=True, capture_output=True).stdout
        assets = [dict(name=f"Ferry-macos-arm64.{end}", browser_download_url=f"{at}/{end}") for end in ("json", "zip")]
        files["/list"] = json.dumps([dict(tag_name="v" + NEW, published_at="2027-01-02T01:00:00Z", body="## What's Changed\n* Turn pages faster by @someone in https://github.com/a/b/pull/1\n* Keep a note where you left it by @someone in https://github.com/a/b/pull/2\n\n**Full Changelog**: https://github.com/a/b/compare/c...d", assets=assets)]).encode()
UPDATES = "press:other;wait:500;press:updates-open;wait:1200;"
def taken(s):
    """All of it from the screen: look, get it, restart."""
    page, before = Page(s), s.yours()
    p, _ = s.start("old", UPDATES + "press:updates-check;wait-for:updates-take:20000;wait:400;press:updates-take;wait-for:updates-restart:60000;wait:400;press:updates-restart;wait:30000")
    p.wait(120)
    assert page.asked.count("/zip") == 1, page.asked
    if "could not finish local work" in (s.dir / "old.err").read_text():
        # A script ends the app if an answer takes over five seconds, and a busy Mac needs longer than that to unpack one.
        # So the same code finishes it without the app, however long it takes, and the screen carries on from there.
        until("what it had begun to end", lambda: not s.mine())
        assert says(s.app, "FerryVersion") == OLD, "it changed before anybody said so"
        sh(OFFER, "stage", s.app, NEW, s.dir / "next.zip")
        p, _ = s.start("again", UPDATES + "wait-for:updates-restart:20000;wait:400;press:updates-restart;wait:30000"); p.wait(60)
        print("    it was unpacked without the app, which a script would have ended", flush=True)
    until("the new one to settle", lambda: s.story()["phase"] == "good", 90)
    assert says(s.app, "FerryVersion") == NEW
    page.server.shutdown(); return before
def changed(s):
    """An Edge is waiting, and you want Stable after all. It goes, and there's nothing left to restart into."""
    before = s.yours(); s.next(lambda at: None)
    p, out = s.start("old", UPDATES + "wait-for:updates-restart:5000;press:updates-channel-stable;wait-for:updates-check:10000;wait:400"); p.wait(60)
    told = json.loads(out.read_text())
    assert not told["script"]["missed"], told["script"]["missed"]
    assert not any("when you restart" in str(t) for t in told["texts"]), "it still offers to restart"
    assert not (s.beside / "other").exists() and s.story()["told"] and says(s.app, "FerryVersion") == OLD
    return before
def moved(s):
    """You rename the app while another is waiting. That one comes along, and no hidden folder stays behind."""
    before = s.yours(); s.next(lambda at: None)
    p, _ = s.start("here", "wait:1500"); p.wait(60)
    was = s.beside
    os.rename(s.app, s.dir / "My Look.app"); s.app, s.beside = str(s.dir / "My Look.app"), s.dir / ".My Look.app.update"
    restart(s)
    until("the new one to settle", lambda: s.beside.exists() and s.story()["phase"] == "good", 90)
    assert says(s.app, "FerryVersion") == NEW and not was.exists()
    return before
def quiet(s):
    """Nobody is asked until you say so, once when you do, and nobody again when you stop."""
    page, before = Page(s), s.yours()
    def run(name, steps, times):
        page.asked.clear(); p, out = s.start(name, steps); p.wait(60)
        assert not json.loads(out.read_text())["script"]["missed"], f"{name}: a step was missed"
        assert page.asked.count("/list") == times and (times or not page.asked), f"{name}: {page.asked}"
    run("new", "wait:5000;" + UPDATES + "wait:3000", 0)
    run("on", UPDATES + "press:updates-told;wait:6000", 1)
    run("same-day", "wait:6000", 0)
    s.yesterday(); run("next-day", "wait:6000", 1)
    run("off", UPDATES + "press:updates-told;wait:3000", 0)
    s.yesterday(); run("still-off", "wait:6000", 0)
    page.server.shutdown(); return before

def one(name, does):
    s = Swap(name)
    try:
        before = does(s)
        for pid, c in s.mine(): # the one that's open now was asked to do the same as the first
            if "ferry-keeper" not in c: os.kill(pid, signal.SIGKILL)
        p, out = s.start("after", "wait:1500"); p.wait(60)
        told = json.loads(out.read_text())
        assert any("Northbound" in str(t) for t in told["texts"]), told["texts"][:20]
        if s.beside.exists() and s.story()["phase"] == "returned" and not s.story()["told"]:
            said = lambda told: any("didn’t start" in str(t) for t in told["texts"])
            assert said(told), "nobody said it was taken back"
            for run, steps in ("hide", "wait-for:notice-hide:5000;press:notice-hide;wait:1500"), ("again", "wait:1500"):
                p, out = s.start(run, steps); p.wait(60)
            assert not said(json.loads(out.read_text())), "it was said twice"
        after = s.yours()
        for what in before: assert before[what] == after[what], f"{what} changed"
        print("ok  ", name, flush=True); return True
    except Exception as e:
        print("NOT ", name, type(e).__name__, str(e)[:900], (s.beside / "journal.json").read_text() if (s.beside / "journal.json").exists() else "no journal", [c for _, c in s.mine()], flush=True); return False
    finally: s.close()

ways = {"a good one stays, and the old one is kept": good, "one you quit straight away stays, and stays closed": quit_soon, "quitting before the window never uses up a try": quit_early, "one that crashes is taken back": crash, "one that hangs is taken back": hang, "without its helper, the old one still comes back": lost_helper}
ways |= {"one from the page is taken from the screen": taken, "nobody is asked unless you said so": quiet, "an Edge that waits goes when you want Stable": changed, "one that waits comes along when the app moves": moved}
if __name__ == "__main__":
    only = os.environ.get("ONLY", "")
    with ThreadPoolExecutor(2) as pool: done = list(pool.map(lambda w: one(*w), [w for w in ways.items() if only in w[0]]))
    sys.exit(not all(done))
