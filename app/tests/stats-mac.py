"""Reads in the real Mac app, on a shelf that's thrown away, and looks at what it wrote down about how long that took.
node app/build.mjs mac first, then: python3 app/tests/stats-mac.py [app] [folder for pictures]"""
import json, os, sqlite3, subprocess, sys, tempfile, threading, time
from datetime import date
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else here / ".exact/build/macos/Ferry.app")
shots = Path(os.path.abspath(sys.argv[2])) if len(sys.argv) > 2 else None
lab = look.Lab(app, {})
d = lab.dir.name
lib, away = d + "/front.dylib", Path(d, "away")
subprocess.run(["clang", "-dynamiclib", "-fobjc-arc", "-framework", "AppKit", str(here / "tests/InFront.m"), "-o", lib], check=True)
wrong = []

def run(name, steps, watched=True, leave=None, size="1120", scheme="light"):
    """`leave` is how long until they look away, and for how long."""
    out = str(shots / name) if shots else f"{d}/{name}"
    env = {**lab.env, "IN_FRONT_AWAY": str(away), "DYLD_INSERT_LIBRARIES": lib} if watched else lab.env
    began = time.time()
    p = subprocess.Popen([lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-appearance", scheme, "--exact-settings-dir", tempfile.mkdtemp(dir=d), "--exact-probe", f"{d}/{name}.json",
        "--exact-snapshot-png", out + ".png", "--exact-exit-after-probe", "--exact-script", f"resize:{size}:800;wait:900;" + steps], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    if leave:
        time.sleep(leave[0]); away.touch(); time.sleep(leave[1]); away.unlink()
    err = p.communicate(timeout=80)[1]
    try: told = json.loads(Path(f"{d}/{name}.json").read_text())
    except OSError: sys.exit(f"{name} never answered: {err[-600:]}")
    return told, time.time() - began
def rows(table="spent"):
    with sqlite3.connect(f"file:{next(Path(lab.data).rglob('yours.db'))}?mode=ro", uri=True) as db:
        return db.execute(f"select * from {table}").fetchall()
def seconds(): return sum(r[4] for r in rows())
def check(name, ok, *why):
    print("ok  " if ok else "NOT ", name, *(() if ok else why), flush=True)
    if not ok: wrong.append(name)

h = lab.series["Harbour Lights"]
read = f"wait-for:series-{h}:4000;press:series-{h};wait:1500;press:begin;wait:1500;"
turn, leave = "key:x:124;wait:1500;", "key:\x1b:53;wait:900;key:\x1b:53;wait:1500;"
stats = "press:other;wait:500;press:stats-open;wait:1200;"

try:
    told, _ = run("off", read + turn * 3 + leave)
    check("nothing is written until you ask", not rows() and not rows("counting"), rows(), told["script"]["missed"])
    told, _ = run("ask", stats, watched=False)
    check("the page says what it does first", any("It stays on this device" in t for t in told["texts"]), told["texts"])
    told, _ = run("on", stats + "press:stats-on;wait:1000;")
    check("you start it", len(rows("counting")) == 1 and not rows(), rows("counting"), told["script"]["missed"])
    run("unseen", read + turn * 3 + leave, watched=False)
    check("a window nobody's using counts for nothing", not rows(), rows())
    told, whole = run("read", read + turn * 4 + leave)
    first = seconds()
    check("reading is counted, for today", 5 <= first <= whole and {r[1] for r in rows()} == {date.today().isoformat()}, first, whole, rows(), told["script"]["missed"])
    # The page is up for about ten seconds either way, and nobody leaves it.
    run("quit", read + "wait:9000;")
    whole = seconds() - first
    check("quitting writes down the last of it", 8 <= whole <= 13, whole)
    run("away", read + "wait:9000;", leave=(6, 5))
    gone = seconds() - first - whole
    check("the time they looked away isn't in it", 2 <= gone <= whole - 4, gone, whole)
    # Three weeks of made-up reading, so the page has something to show.
    with sqlite3.connect(next(Path(lab.data).rglob("yours.db"))) as db:
        shelf, about, series = db.execute("select shelf, about, series from spent limit 1").fetchone()
        db.execute("update counting set began = date('now', 'localtime', '-20 days')")
        for n in range(1, 21):
            for hour, most in ((8, 700), (13, 400), (21, 2400), (22, 1500)):
                if (n * hour) % 5: db.execute("insert or ignore into spent values(?, date('now', 'localtime', ?), ?, ?, ?, ?, ?)", (shelf, f"-{n} days", hour, about, most + 37 * n, int(hour == 21), series))
    for size, scheme in (("1120", "light"), ("420", "dark")):
        told, _ = run(f"page-{size}", stats + "press:stats-over-all;wait:900;", size=size, scheme=scheme, watched=False)
        check(f"the page adds it up, {size} wide", any(t.startswith("Most between 21:00") for t in told["texts"]), told["texts"], told["script"]["missed"])
    told, _ = run("sure", stats + "press:stats-over-all;wait:900;press:stats-forget;wait:600;", size="420", watched=False)
    check("it asks before it goes", any("goes for good" in t for t in told["texts"]), told["script"]["missed"])
    told, _ = run("forget", stats + "press:stats-over-all;wait:900;press:stats-forget;wait:600;press:stats-yes;wait:1000;", watched=False)
    check("forgetting leaves nothing but that it's on, from today", not rows() and [r[2] for r in rows("counting")] == [date.today().isoformat()], rows("counting"), told["script"]["missed"])
finally: lab.close()
sys.exit(bool(wrong))
