"""Whatever was open when Ferry stopped is open again, even when it was killed. resume.py APP
Each case opens something, kills the app outright, starts it again and touches nothing."""
import json, os, signal, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(__file__)); import look

def run(lab, settings, script, out, kill):
    args = [lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-settings-dir", settings, "--exact-script", "resize:1120:800;wait:900;" + script]
    if kill:
        p = subprocess.Popen(args + ["--exact-probe", out + ".first.json"], env=lab.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(kill); p.send_signal(signal.SIGKILL); p.wait(); return None
    subprocess.run(args + ["--exact-probe", out + ".json", "--exact-exit-after-probe", "--exact-snapshot-png", out + ".png"], env=lab.env, capture_output=True, timeout=60)
    return json.load(open(out + ".json"))

def case(app, out, name, steps, wants, never=()):
    lab = look.Lab(app, {})
    try:
        settings = tempfile.mkdtemp(dir=lab.dir.name); to = f"{out}-{name}"
        run(lab, settings, steps(lab), to, 14)
        seen = run(lab, settings, "wait:2500", to, 0)
        words = " | ".join(map(str, seen["texts"])) if isinstance(seen["texts"], list) else str(seen["texts"])
        good = all(w in words for w in wants) and not any(w in words for w in never)
        print("ok" if good else "FAILED", name, "" if good else words[:500], flush=True); return good
    finally: lab.close()

def main():
    app, out = sys.argv[1:]
    north = lambda lab: f"wait-for:series-{lab.series['Northbound']}:4000;press:series-{lab.series['Northbound']};wait-for:chapters:4000;wait:400;"
    cases = [
        ("chapter", lambda lab: north(lab) + "press:begin;wait:2000;", ["Chapter 5", "2 of 3"]),
        ("series", north, ["Continue Chapter 5, page 2"]),
        ("two", lambda lab: north(lab) + "press:beside-page;wait:900;press:beside-here;wait:1200;press:pane-begin;wait:2500;", ["Continue Chapter 5, page 2", "Northbound, Chapter 5", "2 of 3"]),
        ("shelf", lambda lab: north(lab) + "press:begin;wait:1500;key:escape;wait:600;key:escape;wait:900;", ["Northbound"]),
    ]
    with ThreadPoolExecutor(3) as pool: done = list(pool.map(lambda c: case(app, out, *c), cases))
    sys.exit(not all(done))
main()
