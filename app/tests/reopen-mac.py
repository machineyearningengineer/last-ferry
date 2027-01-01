"""Closes the Mac app in the middle of a chapter and opens it again while its library is slow to open.
The chapter has to come back by itself, with nothing pressed. reopen-mac.py [APP]"""
import json, os, shutil, subprocess, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import look

app = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else look.HERE / "app/.exact/build/macos/Ferry.app")
lab = look.Lab(app, {})
# A Mac app's own temporary folder, wherever TMPDIR says.
temp = subprocess.check_output(["getconf", "DARWIN_USER_TEMP_DIR"], text=True).strip() + lab.name
try:
    kept = tempfile.mkdtemp(dir=lab.dir.name)
    def run(name, steps):
        probe, shot = f"{kept}/{name}.json", os.environ.get("SHOT", kept) + f"/{name}.png"
        subprocess.run([lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-appearance", "dark", "--exact-settings-dir", kept, "--exact-probe", probe,
            "--exact-snapshot-png", shot, "--exact-exit-after-probe", "--exact-script", steps], env=lab.env, capture_output=True, timeout=60)
        return json.load(open(probe))
    run("read", f"resize:1120:760;wait:900;press:series-{lab.series['Northbound']};wait-for:begin:4000;wait:600;press:begin;wait:3500")
    # What was streamed last time is cleared away before the library opens. A lot of it takes a while.
    left = os.path.join(temp, "ferry-stream")
    for n in range(20):
        os.makedirs(f"{left}/{n}")
        for m in range(1000): open(f"{left}/{n}/{m}", "w").close()
    told = run("again", "wait:7000")["texts"]
    assert not any("couldn’t" in t for t in told), told
    assert any(t.startswith("Chapter ") for t in told) and "Northbound" not in told[:1], told
    assert not os.listdir(left), "what was streamed is still there"
    print("ok  a chapter comes back while the library is still opening")
finally:
    lab.close(); shutil.rmtree(temp, ignore_errors=True)
