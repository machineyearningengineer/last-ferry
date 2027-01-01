"""Looks closer and further away in the real Mac app, in a strip and in book pages, on a shelf that's thrown away.
node app/build.mjs mac first, then: python3 app/tests/zoom-mac.py [app] [folder for pictures]"""
import colorsys, json, os, struct, subprocess, sys, tempfile, zlib
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else here / ".exact/build/macos/Ferry.app")
shots = Path(os.path.abspath(sys.argv[2])) if len(sys.argv) > 2 else None

def drawing(n, w, h, panels):
    """Panels with a sun in each, and as many squares in the corner as the page's number."""
    gap, rows, hue = w // 40, [], n * 0.13 % 1
    dot = lambda a, s, v: bytes(int(255 * c) for c in colorsys.hsv_to_rgb((hue + a) % 1, s, v))
    white, ink = b"\xf7\xf3\xea", b"\x14\x18\x24"
    tall = h // panels
    for y in range(h):
        p, at = divmod(y, tall)
        inside = w - 2 * gap
        if at < gap or p >= panels: rows.append(b"\0" + white * w); continue
        line, cy, r = tall * 2 // 3, tall * 2 // 5, tall // 6
        base = dot(p * .07, .4, .9) if at < line else dot(p * .07 + .5, .6, .4)
        half = int(max(0, r * r - (at - cy) ** 2) ** .5) if at < line else 0
        cx = inside * (1 + p % 3) // 4
        row = bytearray(base * inside)
        if half: row[3 * (cx - half):3 * (cx + half)] = dot(p * .07 + .15, .25, 1) * (2 * half)
        if p == 0 and gap * 2 < at < gap * 4:
            for i in range(n): row[3 * gap * (2 * i + 1):3 * gap * (2 * i + 2)] = ink * gap
        rows.append(b"\0" + white * gap + bytes(row) + white * gap)
    k = lambda t, b: struct.pack(">I", len(b)) + t + b + struct.pack(">I", zlib.crc32(t + b))
    return b"\x89PNG\r\n\x1a\n" + k(b"IHDR", struct.pack(">2I5B", w, h, 8, 2, 0, 0, 0)) + k(b"IDAT", zlib.compress(b"".join(rows), 1)) + k(b"IEND", b"")

lab = look.Lab(app, {})
for title, shape in (("Strip", (800, 1760, 3)), ("Pages", (800, 1200, 2))):
    to = Path(lab.home, "Comics", title, "Chapter 1")
    to.mkdir(parents=True)
    for n in range(1, 11): (to / f"{n:02}.png").write_bytes(drawing(n, *shape))
lab.cli("look")
ids = {s["title"]: s["id"] for s in lab.cli("series")["series"]}
kept = tempfile.mkdtemp(dir=lab.dir.name)
wrong = []

def run(name, steps, clean=True):
    out = str(shots / name) if shots else f"{kept}/{name}"
    subprocess.run([lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-appearance", "light", "--exact-settings-dir", tempfile.mkdtemp(dir=kept) if clean else kept,
        "--exact-probe", f"{kept}/{name}.json", "--exact-snapshot-png", out + ".png", "--exact-exit-after-probe", "--exact-script", "resize:1120:800;wait:900;" + steps],
        env=lab.env, capture_output=True, timeout=80)
    return json.loads(Path(f"{kept}/{name}.json").read_text())
def opens(title): return f"press:series-{ids[title]};wait:3000;press:offer-window;wait:900;"
def check(name, ok, *why):
    print("ok  " if ok else "NOT ", name, *(() if ok else why))
    if not ok: wrong.append(name)
plus, less, fit = "key:+:24;wait:60;", "key:-:27;wait:60;", "press:key-fit;wait:60;"

try:
    for kind in ("Strip", "Pages"):
        begin, low = opens(kind), kind.lower()
        told = run(f"{low}-100", begin + "wait-for:near:200;")
        check(f"{low}: nothing about it until you start", told["script"]["missed"] == ["wait-for:near:200"] and not any(t.endswith("%") for t in told["texts"]), told["script"]["missed"], told["texts"])
        told = run(f"{low}-closer", begin + plus + plus + "wait:500;")
        check(f"{low}: twice closer says 150%", not told["script"]["missed"] and "150%" in told["texts"], told["script"]["missed"], told["texts"])
        told = run(f"{low}-200", begin + plus * 3 + "wait:500;")
        check(f"{low}: 200%", "200%" in told["texts"], told["texts"])
        told = run(f"{low}-gone", begin + plus + "wait:2600;wait-for:near:200;")
        check(f"{low}: and then it goes", told["script"]["missed"] == ["wait-for:near:200"], told["script"]["missed"], told["texts"])
        told = run(f"{low}-fit", begin + plus + plus + "wait:400;" + fit + "wait:500;")
        check(f"{low}: Command-0 fits it", "100%" in told["texts"], told["texts"])
        told = run(f"{low}-pressed", begin + plus + plus + "wait:400;press:near;wait:500;")
        check(f"{low}: so does pressing the sign", "100%" in told["texts"], told["script"]["missed"], told["texts"])
    told = run("strip-50", opens("Strip") + less * 2 + "wait:500;")
    check("strip: further away", "50%" in told["texts"], told["texts"])
    # This is how a key is heard while one of the controls has the keyboard. CheckReader.swift presses it on the page itself.
    escape = "key:\x1b:53;wait:900;"
    told = run("pages-escape", opens("Pages") + plus * 2 + "wait:400;" + escape + "key:x:36;wait:500;")
    check("pages: Esc makes it whole and keeps the book open", "100%" in told["texts"] and any(" of 10" in t for t in told["texts"]), told["script"]["missed"], told["texts"])
    told = run("pages-escape-twice", opens("Pages") + plus * 2 + "wait:400;" + escape * 2 + "wait:900;")
    check("pages: and the next Esc closes it", not any(" of 10" in t or t.endswith("%") for t in told["texts"]), told["texts"])
    told = run("pages-less", opens("Pages") + less + "wait:400;wait-for:near:200;")
    check("pages: never smaller than they fit", told["script"]["missed"] == ["wait-for:near:200"], told["texts"])
    # How close you were is the book's, so it goes when you leave. While it isn't 100% the controls say so.
    leave, again = "press:leave;wait:2000;", lambda title: f"press:series-{ids[title]};wait:3000;"
    for name, first, then, keys, was in (("strip-left", "Strip", "Strip", less * 2, "50%"), ("strip-to-pages", "Strip", "Pages", less * 2, "50%"), ("pages-to-strip", "Pages", "Strip", plus * 3, "200%")):
        before = run(name + "-before", opens(first) + keys + "wait:2500;key:x:36;wait:600;")
        told = run(name, opens(first) + keys + "wait:400;" + leave + again(then))
        check(f"{name}: leaving puts it back", was in before["texts"] and not told["script"]["missed"] and any(" of 10" in t for t in told["texts"]) and not any(t.endswith("%") for t in told["texts"]), before["texts"], told["script"]["missed"], told["texts"])
    # Somewhere in the middle, closer and back leaves you there, and so does opening it again.
    def on(told): return [t for t in told["texts"] if " of 10" in t]
    there, bars = opens("Strip") + "scroll:strip:5200;wait:900;", "wait:2500;key:x:36;wait:600;"
    a = on(run("strip-mid", there))
    b = on(run("strip-mid-out", there + less * 2 + "wait:500;" + fit + bars))
    c = on(run("strip-mid-in", there + plus * 3 + "wait:500;" + fit + bars))
    d = on(run("strip-mid-kept", there + plus * 3 + bars, clean=False))
    e = on(run("strip-again", "wait:5000;key:x:36;wait:600;", clean=False))
    check("strip: your place stays", a and a == b == c == d == e, a, b, c, d, e)
finally:
    lab.close()
sys.exit(bool(wrong))
