"""Goes from panel to panel in the real Mac app, on pages it draws, on a shelf that's thrown away.
node app/build.mjs mac first, then: python3 app/tests/panels-mac.py [app] [folder for pictures]"""
import json, os, struct, subprocess, sys, tempfile, zlib
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else here / ".exact/build/macos/Ferry.app")
shots = Path(os.path.abspath(sys.argv[2])) if len(sys.argv) > 2 else None
if shots: shots.mkdir(parents=True, exist_ok=True)

PAPER, INK, W, H = (247, 243, 234), (20, 24, 36), 1200, 1800
SKY = dict(a=(196, 74, 60), b=(226, 160, 58), c=(70, 132, 84), d=(58, 96, 170), e=(122, 78, 160), f=(40, 150, 160), g=(150, 100, 60))
L, R = (60, 580), (620, 1140)
# One across the top and two under it. One drawing with no panels in it. Two across, over one.
PAGES = [
    [("a", (60, 1140), (60, 760)), ("b", L, (800, 1740)), ("c", R, (800, 1740))],
    [("g", (0, 1200), (0, 1800))],
    [("d", L, (60, 760)), ("e", R, (60, 760)), ("f", (60, 1140), (800, 1740))],
]

def drawing(panels):
    """Each has a colour of its own, a moon up in a corner, a hill clear of the middle, and a line round it."""
    rows = []
    for y in range(H):
        row = bytearray(bytes(PAPER) * W)
        for name, (x0, x1), (y0, y1) in panels:
            if not y0 <= y < y1: continue
            w, h, sky, whole = x1 - x0, y1 - y0, SKY[name], x1 - x0 == W
            line = [INK] * w if not whole and (y - y0 < 6 or y1 - y <= 6) else [sky] * w
            if line[0] == sky:
                r, cx, cy = min(w, h) // 9, w // 5, h // 5
                half = int(max(0, r * r - (y - y0 - cy) ** 2) ** .5)
                for x in range(cx - half, cx + half): line[x] = PAPER
                up = y - y0 - h * 3 // 4
                if up > 0:
                    for x in range(w):
                        if x * 9 > w * 5 and up * 4 > abs(x - w * 7 // 9): line[x] = tuple(c * 2 // 3 for c in sky)
                if not whole: line[:6] = line[-6:] = [INK] * 6
            row[3 * x0:3 * x1] = b"".join(map(bytes, line))
        rows.append(b"\0" + bytes(row))
    k = lambda t, b: struct.pack(">I", len(b)) + t + b + struct.pack(">I", zlib.crc32(t + b))
    return b"\x89PNG\r\n\x1a\n" + k(b"IHDR", struct.pack(">2I5B", W, H, 8, 2, 0, 0, 0)) + k(b"IDAT", zlib.compress(b"".join(rows), 1)) + k(b"IEND", b"")

def sees(png):
    """Whose colour is in the middle of the picture, and how much of its width and height that panel has."""
    bmp = str(png) + ".bmp"
    subprocess.run(["sips", "-s", "format", "bmp", str(png), "--out", bmp], check=True, capture_output=True)
    data = Path(bmp).read_bytes(); os.unlink(bmp)
    at, w, h, bits = (*struct.unpack_from("<I", data, 10), *struct.unpack_from("<2i", data, 18), *struct.unpack_from("<H", data, 28))
    step, line = bits // 8, (w * bits // 8 + 3) // 4 * 4
    def near(x, y):
        o = at + (h - 1 - y if h > 0 else y) * line + x * step
        b, g, r = data[o:o + 3]
        name, off = min(((n, sum(abs(p - q) for p, q in zip((r, g, b), c))) for n, c in SKY.items()), key=lambda x: x[1])
        return name if off < 60 else ""
    h = abs(h); mid = near(w // 2, h // 2)
    def most(line, long):
        """From the first of it to the last, on whichever line has most. The bottom of a page can't come up to the middle."""
        found = [[at for at in range(0, long, 4) if line(at, n) == mid] for n in (1, 2, 3)]
        return max((f[-1] - f[0]) / long if f else 0 for f in found)
    return mid, most(lambda x, n: near(x, h * n // 4), w), most(lambda y, n: near(w * n // 4, y), h)

lab = look.Lab(app, {})
to = Path(lab.home, "Comics", "Panels", "Chapter 1"); to.mkdir(parents=True)
for n, panels in enumerate(PAGES, 1): (to / f"{n:02}.png").write_bytes(drawing(panels))
lab.cli("look")
id = {s["title"]: s["id"] for s in lab.cli("series")["series"]}["Panels"]
kept, wrong = tempfile.mkdtemp(dir=lab.dir.name), []

def run(name, steps, size="700:900"):
    out = str(shots / name) if shots else f"{kept}/{name}"
    subprocess.run([lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-appearance", "light", "--exact-settings-dir", tempfile.mkdtemp(dir=kept),
        "--exact-probe", f"{kept}/{name}.json", "--exact-snapshot-png", out + ".png", "--exact-exit-after-probe", "--exact-script",
        f"resize:{size};wait:900;press:series-{id};wait:3000;press:offer-window;wait:900;" + steps], env=lab.env, capture_output=True, timeout=80)
    return json.loads(Path(f"{kept}/{name}.json").read_text()), Path(out + ".png")
def check(name, ok, *why):
    print("ok  " if ok else "NOT ", name, *(() if ok else why))
    if not ok: wrong.append(name)

z, on, esc, bars = "key:z:6;wait:700;", "key:x:124;wait:700;", "key:\x1b:53;wait:700;", "key:x:36;wait:700;"
try:
    # Where each press takes you, and whether that panel fills the window one way or the other.
    for n, panel in enumerate("abcgdef"):
        told, png = run(f"{n + 1}-{panel}", z + on * n + "wait:2200;")
        mid, across, down = sees(png)
        check(f"{n} presses on is {panel}", mid == panel and not told["script"]["missed"] and (panel == "g" or max(across, down) > .8), mid, across, down, told["script"]["missed"])
    told, png = run("start", z)
    check("it says how close it is", any(t.endswith("%") and t != "100%" for t in told["texts"]), told["texts"])
    told, png = run("whole", z + on + esc + "key:x:36;wait:400;")
    check("Escape puts the page back", "100%" in told["texts"] and any(" of 3" in t for t in told["texts"]), told["texts"])
    told, png = run("bars", z + on * 4 + bars)
    check("the page you're on follows", any("3 of 3" in t for t in told["texts"]), told["texts"])
    # Quick presses, all of them while something's moving.
    told, png = run("quick", z + "key:x:124;wait:60;" * 4 + "wait:2500;")
    check("quick presses each count", sees(png)[0] == "d", sees(png))
    # Part of the way through the turn.
    run("turning", z + on * 3 + "key:x:124;wait:90;")
    # Two pages side by side, in a wide window.
    for n, panel in ((0, "a"), (2, "c"), (4, "d")):
        told, png = run(f"wide-{panel}", z + on * n + "wait:2200;", "1120:800")
        check(f"wide: {n} presses on is {panel}", sees(png)[0] == panel, sees(png))
    # The other way round, once the book says so. Last, because the book keeps it.
    told, png = run("rtl", "key:a:0;wait:900;press:way-rtl;wait:600;key:\x1b:53;wait:900;" + z + "key:x:123;wait:700;wait:2200;")
    check("right to left: the next one is on the right", sees(png)[0] == "c" and not told["script"]["missed"], sees(png), told["script"]["missed"])
finally:
    lab.close()
sys.exit(bool(wrong))
