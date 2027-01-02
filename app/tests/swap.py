"""Two real copies of the Mac app change places, and a bad one makes way for the one before it. swap.py [APP]
node app/build.mjs mac and cargo build --release -p ferry first. All of it happens in a home that's thrown away."""
import hashlib, json, os, plistlib, shutil, signal, sqlite3, subprocess, sys, tempfile, time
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
        """The same app as a newer version, changed, packed and put beside the one that's open."""
        made = self.dir / "made/Look.app"
        sh("ditto", self.app, made)
        change(made)
        self.stamp(made, NEW)
        sh("ditto", "-c", "-k", "--keepParent", made, self.dir / "next.zip")
        shutil.rmtree(made.parent)
        sh(OFFER, "stage", self.app, NEW, self.dir / "next.zip")
    def start(self, name, steps, leaves=True):
        out = self.dir / f"{name}.json"
        p = subprocess.Popen([self.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-settings-dir", self.settings, "--exact-probe", str(out), *(["--exact-exit-after-probe"] if leaves else []),
            "--exact-snapshot-png", str(self.dir / f"{name}.png"), "--exact-script", "resize:1120:800;wait:1500;" + steps], env=self.lab.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.ran.append(p)
        return p, out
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
        """Programs started from this copy. Nobody else's can have its path."""
        found = []
        for line in subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines():
            pid, command = line.strip().split(" ", 1)
            if command.lstrip().startswith(str(self.dir) + "/"): found.append((int(pid), command.strip()))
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

def one(name, does):
    s = Swap(name)
    try:
        before = does(s)
        for pid, c in s.mine(): # the one that's open now was asked to do the same as the first
            if "ferry-keeper" not in c: os.kill(pid, signal.SIGKILL)
        p, out = s.start("after", "wait:1500"); p.wait(60)
        told = json.loads(out.read_text())
        assert any("Northbound" in str(t) for t in told["texts"]), told["texts"][:20]
        after = s.yours()
        for what in before: assert before[what] == after[what], f"{what} changed"
        print("ok  ", name, flush=True); return True
    except Exception as e:
        print("NOT ", name, type(e).__name__, str(e)[:900], (s.beside / "journal.json").read_text() if (s.beside / "journal.json").exists() else "no journal", [c for _, c in s.mine()], flush=True); return False
    finally: s.close()

ways = {"a good one stays, and the old one is kept": good, "one you quit straight away stays, and stays closed": quit_soon, "quitting before the window never uses up a try": quit_early, "one that crashes is taken back": crash, "one that hangs is taken back": hang, "without its helper, the old one still comes back": lost_helper}
only = os.environ.get("ONLY", "")
with ThreadPoolExecutor(2) as pool: done = list(pool.map(lambda w: one(*w), [w for w in ways.items() if only in w[0]]))
sys.exit(not all(done))
