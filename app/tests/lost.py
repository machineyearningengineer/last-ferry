"""Pictures that can't be had, and then can. lost.py APP OUT [name…]. The engine's door hangs up on everybody for a while, the
way a firewall makes it. Never touches the real library."""
import json, os, subprocess, sys, tempfile
import look

app, out, only = sys.argv[1], sys.argv[2], sys.argv[3:]
os.makedirs(out, exist_ok=True)

def colour(png):
    """How much of a picture is bright, which is only ever somebody's cover or page."""
    bmp = png + ".bmp"; subprocess.run(["sips", "-s", "format", "bmp", png, "--out", bmp], check=True, capture_output=True)
    raw = open(bmp, "rb").read(); os.remove(bmp)
    step, dots = raw[28] // 8, raw[int.from_bytes(raw[10:14], "little"):]
    some = [dots[i:i + 3] for i in range(0, len(dots) - step, step * 97)]
    return sum(max(d) - min(d) > 90 for d in some) / len(some)

HELD = "Ferry can’t show your pictures."
# A wait-for over 5000 is refused outright.
PLACES = {
    "shelf": "wait-for:series-{north}:5000;",
    "covers": "wait-for:series-{north}:5000;press:series-{north};wait-for:chapters:5000;wait:600;press:choose-cover;wait-for:cover-grid:5000;",
    "page": "wait-for:series-{north}:5000;press:series-{north};wait-for:chapters:5000;wait:600;press:begin;wait-for:book:5000;",
}
bad = 0
with tempfile.TemporaryDirectory(prefix="ferryshut.") as d:
    lib = d + "/shut.dylib"
    subprocess.run(["clang", "-dynamiclib", "-o", lib, str(look.HERE / "app/tests/shut.c")], check=True)
    lab = look.Lab(app, {})
    try:
        ids = {n.split()[0].lower(): i for n, i in lab.series.items()}
        ids["north"] = lab.series["Northbound"]
        for name, steps in PLACES.items():
            if only and name not in only: continue
            seen = {}
            # Shut all along, shut and then opened, and never shut.
            for how, shut, wait in (("lost", 999, 9000), ("back", 9, 17000), ("fine", 0, 9000)):
                lab.env = {**lab.env, "DYLD_INSERT_LIBRARIES": lib, "FERRY_SHUT": str(shut)}
                to = f"{out}/{name}-{how}"
                missed = lab.shoot(to, "1120", "light", steps.format(**ids) + f"wait:{wait};")
                if missed: print("NOT ", name, how, "missed", missed); bad += 1; continue
                seen[how] = (colour(to + ".png"), any(HELD in t for t in json.load(open(to + ".json"))["texts"]))
            if len(seen) < 3: continue
            (lost, said), (back, still), (fine, never) = seen["lost"], seen["back"], seen["fine"]
            ok = said and not still and not never and lost < fine / 4 and abs(back - fine) < fine / 10
            print("ok  " if ok else "NOT ", name, {k: (round(c, 3), s) for k, (c, s) in seen.items()}); bad += not ok
    finally: lab.close()
sys.exit(bool(bad))
