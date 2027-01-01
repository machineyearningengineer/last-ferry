"""A newer Ferry is put where this one is open. It says so once all of it is there, and Restart opens that one. renew.py APP
What's put there is a stand-in that only leaves a note, so nothing opens a real library."""
import json, os, plistlib, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import look

def stand_in(at, note, name):
    os.makedirs(at + "/Contents/MacOS")
    with open(at + "/Contents/Info.plist", "wb") as f: plistlib.dump({"CFBundleIdentifier": name + ".next", "CFBundleExecutable": "next", "CFBundlePackageType": "APPL", "LSUIElement": True}, f)
    with open(at + "/Contents/MacOS/next", "w") as f: f.write(f"#!/bin/sh\ndate > '{note}'\n")
    os.chmod(at + "/Contents/MacOS/next", 0o755)

def words(probe):
    seen = json.load(open(probe))["texts"]
    return " | ".join(map(str, seen)) if isinstance(seen, list) else str(seen)

lab = look.Lab(os.path.abspath(sys.argv[1]), {})
ran = []
try:
    def start(steps, *more):
        p = subprocess.Popen([lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-settings-dir", tempfile.mkdtemp(dir=lab.dir.name), "--exact-script", "resize:1120:800;" + steps, *more],
            env=lab.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        ran.append(p); return p
    here, old, note = lab.app, lab.app + ".old", lab.dir.name + "/opened"
    def swap(signed):
        os.rename(here, old); stand_in(here, note, lab.name)
        if signed: subprocess.run(["codesign", "-fs", "-", here], check=True, capture_output=True)
    def back(): subprocess.run(["rm", "-rf", here], check=True); os.rename(old, here)
    def probed(name): return ["--exact-probe", f"{lab.dir.name}/{name}.json", "--exact-exit-after-probe"]

    p = start("wait:9000", *probed("same")); p.wait(60)
    assert "New version ready" not in words(lab.dir.name + "/same.json"), "said so with nothing new there"
    p = start("wait:12000", *probed("half")); time.sleep(5); swap(False); p.wait(60); back()
    assert "New version ready" not in words(lab.dir.name + "/half.json"), "said so before all of it was there"
    shot = ["--exact-snapshot-png", os.environ["SHOT"]] if "SHOT" in os.environ else []
    p = start("wait-for:notice-do:20000;wait:600", *probed("whole"), *shot); time.sleep(5); swap(True); p.wait(60); back()
    assert "New version ready" in words(lab.dir.name + "/whole.json"), words(lab.dir.name + "/whole.json")[:500]
    assert not os.path.exists(note), "it opened by itself"
    p = start("wait-for:notice-do:20000;wait:600;press:notice-do;wait:20000", *probed("gone")); time.sleep(5); swap(True); p.wait(60)
    assert not os.path.exists(lab.dir.name + "/gone.json"), "it stayed open"
    for _ in range(100):
        if os.path.exists(note): break
        time.sleep(.1)
    assert os.path.exists(note), "the new one didn't open"
    print("ok  a newer Ferry is offered once it's whole, and Restart opens it")
finally:
    for p in ran:
        if p.poll() is None: p.kill(); p.wait()
    lab.close()
