"""Works the bar under a page and the drawer that grows out of it, in the real Mac app, on a shelf that's thrown away.
drawer.py [APP] checks them. drawer.py APP OUT takes pictures of them instead, at a phone's width and a Mac's.
Build first: node app/build.mjs mac"""
import json, os, struct, subprocess, sys, tempfile, zlib
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = sys.argv[1] if len(sys.argv) > 1 else str(here / ".exact/build/macos/Ferry.app")
COUNTS = {1: 16, 2: 5, 3: 40, 4: 200}
# A page is all black, all white or all one colour, so the bar is seen on each.
INKS = [(0, 0, 0), (255, 255, 255), (196, 92, 60)]

def plain(colour, w=300, h=440):
    k = lambda t, b: struct.pack(">I", len(b)) + t + b + struct.pack(">I", zlib.crc32(t + b))
    return b"\x89PNG\r\n\x1a\n" + k(b"IHDR", struct.pack(">2I5B", w, h, 8, 2, 0, 0, 0)) + k(b"IDAT", zlib.compress((b"\0" + bytes(colour) * w) * h)) + k(b"IEND", b"")

def crossing(lab):
    """A series with a short chapter, a long one and enough of them to scroll."""
    for c in range(1, 31):
        for maker in ("", " [Lantern]") if c == 1 else ("",):
            to = Path(lab.home, "Comics", "Crossing", f"Chapter {c}{maker}"); to.mkdir(parents=True)
            for n in range(COUNTS.get(c, 3)): (to / f"{n + 1:03}.png").write_bytes(plain((90, 70, 140) if maker else INKS[n % 3] if c < 5 else (40 + 7 * c, 90, 120)))
    lab.cli("look")
    id = next(s["id"] for s in lab.cli("series")["series"] if s["title"] == "Crossing")
    return [w["release"] for w in lab.cli("shelf", "--series", id)["works"]]

def opened(lab, release, page):
    """Carries on with one chapter at one page, straight from the shelf. A series behind it has rows with the same names as the
    drawer's, and a press would look for one there."""
    lab.cli("read", release, "--page", str(page))
    return "wait:600;key:c:8;wait-for:reader-links:5000;wait:1500;press:offer-window;wait:600;"

def pictures(out):
    lab = look.Lab(app, {}); missed = []
    try:
        all = crossing(lab)
        print(len(all), "chapters")
        for size in os.environ.get("SIZES", "420 1120").split():
            def shot(name, chapter, page, steps=""):
                bad = lab.shoot(f"{out}/{name}-{size}", size, os.environ.get("SCHEME", "dark"), opened(lab, all[chapter - 1], page) + steps)
                Path(f"{out}/{name}-{size}.json").unlink(missing_ok=True)
                print(name, size, bad or "ok", flush=True); missed.extend(bad)
            only = os.environ.get("ONLY", "").split()
            for name, *rest in [
                ("page", 1, 9, "press:page-entry;wait:900;"),
                ("chapters", 1, 9, "press:contents;wait:900;"),
                ("chapter-more", 1, 9, f"press:contents;wait:900;press:others-{all[1]};wait:900;"),
                ("more", 1, 9, "press:reader-links;wait:900;"),
                ("more-editions", 1, 9, "press:reader-links;wait:900;press:editions-here;wait:900;"),
                ("bar-black", 1, 7), ("bar-white", 1, 11), ("bar-colour", 1, 9),
                ("route-5", 2, 3), ("route-40", 3, 20), ("route-200", 4, 100),
            ]:
                if not only or name in only: shot(name, *rest)
    finally: lab.close()
    return missed

def pixels(png):
    """The drawer's own part of a picture, as plain colours, without the bar at the bottom where the light moves."""
    bmp = png + ".bmp"; subprocess.run(["sips", "-s", "format", "bmp", png, "--out", bmp], check=True, capture_output=True)
    data = Path(bmp).read_bytes(); start, = struct.unpack_from("<I", data, 10); w, h = struct.unpack_from("<ii", data, 18); deep = struct.unpack_from("<H", data, 28)[0] // 8
    wide = (w * deep + 3) // 4 * 4; rows = [data[start + wide * y:start + wide * (y + 1)] for y in range(abs(h))]
    if h > 0: rows.reverse()
    return [r[:w * deep] for r in rows[:len(rows) * 88 // 100]]

SHADE = 4  # out of 255
def same(a, b):
    a, b = pixels(a), pixels(b)
    # A rounded edge can settle a shade apart between two drawings of it. That isn't a difference you'd see.
    off = sum(1 for x, y in zip(a, b) if x != y and max(abs(m - n) for m, n in zip(x, y)) > SHADE)
    return len(a) == len(b) and off == 0, off

# A script's keys go to the app and not to the field, so Return in the field is `submit`.
ESC = "key:x:53;"
def checks():
    """The bar and its drawer, worked with presses and real keys."""
    lab = look.Lab(app, {}); wrong = []
    try:
        all = crossing(lab); two = all[1]
        with tempfile.TemporaryDirectory() as out:
            def run(name, steps, size="1120", on=None, says=(), never=(), gone=(), page=9):
                to = f"{out}/{len(os.listdir(out))}"
                steps = opened(lab, all[0], page) + steps + "".join(f"wait-for:{g}:200;" for g in gone)
                missed = lab.shoot(to, size, "dark", steps); told = json.loads(Path(to + ".json").read_text())
                bad = [m for m in missed if m not in [f"wait-for:{g}:200" for g in gone]] + [f"{g} is still there" for g in gone if f"wait-for:{g}:200" not in missed]
                bad += [f"doesn't say {s}" for s in says if s not in told["texts"]] + [f"says {s}" for s in never if s in told["texts"]]
                if on is not None and told["focused_test_id"] != on: bad.append(f"the keyboard is on {told['focused_test_id']!r}")
                print("NOT " if bad else "ok  ", name, bad or "", flush=True)
                if bad: wrong.append(name)
                return to + ".png"
            count = "press:page-entry;wait-for:page-number:2000;wait:500;"
            typed = lambda what: count + f"type:page-number:{what};wait:200;submit:page-number;wait:1500;"
            for size in ("420", "1120"):
                run(f"pressing the count is typing, at {size}", count, size, on="page-number", says=["of 16"])
                run(f"12 goes to 12, at {size}", typed("12"), size, says=["12 of 16" if size == "420" else "11–12 of 16"], gone=["page-number", "drawer-page"])
            run("50% goes past the first 8, to 9", typed("50%"), "420", says=["9 of 16"], gone=["page-number"], page=2)
            run("99 goes to the end", typed("99"), "420", says=["16 of 16"], gone=["page-number"])
            run("0 goes to the start", typed("0"), "420", says=["1 of 16"], gone=["page-number"])
            # Escape in the field is checked by hand: a script's keys go to the page while a field has the keyboard.
            run("so does going elsewhere", count + "type:page-number:12;wait:200;press:contents;wait:900;wait-for:drawer-chapters:200;", "420", says=["9 of 16"], gone=["page-number"])

            chapters = "press:contents;wait-for:drawer-chapters:3000;wait:700;"
            further = f"press:others-{two};wait-for:step-back:2000;wait:700;"
            # The same list, once untouched and once after going in and back. It has to be the same picture.
            for how, ready in {
                "scrolled": "scroll:contents-list:500;wait:500;",
                "searched": "type:seek-here:2;wait:700;",
                "turned round": "press:flip-here;wait:700;",
            }.items():
                row = {"scrolled": all[11], "searched": all[1], "turned round": all[1]}[how]
                into = f"press:others-{row};wait-for:step-back:2000;wait:700;"
                left = run(f"a list {how}", chapters + ready, gone=["step-back"])
                for way, back in {"the arrow": "press:step-back;wait:900;", "Escape": ESC + "wait:900;"}.items():
                    again = run(f"{way} comes back to the list {how}", chapters + ready + into + back + "wait-for:drawer-chapters:200;", gone=["step-back"])
                    alike, off = same(left, again)
                    print("ok  " if alike else "NOT ", "  and it's as you left it", "" if alike else f"{off} rows of it differ")
                    if not alike: wrong.append(f"{how}, {way}")
            run("nothing opens over the drawer", chapters + further + "wait-for:drawer-chapters:200;", gone=["sheet", "stage-away"])
            run("Escape twice closes it", chapters + further + ESC + "wait:700;" + ESC + "wait:900;", gone=["drawer-chapters", "step-back"], says=["9–10 of 16"])
            more = "press:reader-links;wait-for:drawer-more:3000;wait:600;press:editions-here;wait-for:step-back:2000;wait:600;"
            run("other editions are a step further into More", more, "420", says=["Lantern"])
            run("and Escape goes back to More", more + ESC + "wait:900;wait-for:drawer-more:200;", "420", gone=["step-back"])
    finally: lab.close()
    return wrong

if __name__ == "__main__":
    if len(sys.argv) > 2:
        os.makedirs(sys.argv[2], exist_ok=True)
        sys.exit(bool(pictures(os.path.abspath(sys.argv[2]))))
    sys.exit(bool(checks()))
