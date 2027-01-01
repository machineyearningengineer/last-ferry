"""Works the real Mac app with keys, on a shelf that's thrown away. node app/build.mjs mac first, then:
python3 app/tests/keys-mac.py [app]"""
import json, re, sys, tempfile
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = sys.argv[1] if len(sys.argv) > 1 else str(here / ".exact/build/macos/Ferry.app")

# One key can't mean two things in one place. KeyW is where W is, so it's also what an American keyboard types there.
def typed(key): return re.sub(r"Shift\+Key([A-Z])$", r"\1", key) if key.startswith("Shift+Key") else key[-1].lower() if re.fullmatch("Key[A-Z]", key) else key
seen = {}
for id, places, keys in re.findall(r'Key\(id="([^"]+)", says="[^"]+", on="([^"]+)", keys="([^"]+)"', (here / "screens/keys.contract").read_text()):
    for place in places.split():
        for key in map(typed, keys.split()):
            other = seen.setdefault((place, key), id)
            assert other == id, f"{key} is both {other} and {id} at {place}"
assert len(seen) > 100, "the list wasn't found"

code = dict(up=126, down=125, left=123, right=124, esc=53, enter=36, home=115, end=119)
def keys(*names): return "".join((f"key:x:{code[n]};" if n in code else f"key:{n}:200;") + "wait:400;" for n in names)
series = "wait-for:series-{north}:4000;press:series-{north};wait-for:chapters:4000;wait:600;"
# name: (steps, what the keyboard is on at the end, something that's on the screen, or "no" and the id of something that isn't)
checks = {
    "down goes in, and right goes along": ("wait:900;" + keys("down", "l", "l"), "series-{north}", None),
    "a menu takes the arrows": ("wait:900;" + keys("o", "j"), "notes", None),
    "Escape closes it, and down goes to what's under it": ("wait:900;" + keys("o", "esc", "down"), "series-{little}", None),
    "up reaches the filters": ("wait:900;" + keys("down", "up"), "by-progress", None),
    "a sheet takes the arrows": ("wait:900;" + keys("o") + "press:settings-open;wait:900;" + keys("down", "down"), "paper-black", None),
    "the list of keys": ("wait:900;" + keys("?") + "wait:700;", None, "Star this page"),
    "the last chapter and the first": (series + keys("down", "down", "G") + "wait:400;", None, "Chapter 14"),
    "carry on, and look for a chapter": (series + keys("c") + "wait:4500;" + keys("/") + "wait:900;", "seek-here", None),
    # The menu comes a moment after the key, and the book closes meanwhile. The shelf still has to answer.
    "a menu that comes as you leave is gone": ("wait:600;key:c:8;wait-for:reader-links:5000;wait:1200;key:o:31;press:leave;wait:2000;press:series-{fathom};wait-for:chapters:3000;", None, None),
    "writing on a page, then leaving with a press on the menu": ("wait:600;key:c:8;wait-for:reader-links:5000;wait:1200;press:reader-links;wait:400;press:reader-write;wait:900;press:tool-pen;wait:300;press:desk-done;wait:700;press:leave;press:reader-links;wait:2000;press:series-{fathom};wait-for:chapters:3000;", None, None),
}
# The controls go as soon as you read on, and four seconds after the last thing you did with them.
read = "wait:600;key:c:8;wait-for:reader-links:5000;press:offer-page;"
checks |= {
    "the controls wait for you": (read + "wait:2500;wait-for:reader-links:200;", None, None),
    "and then they go": (read + "wait:6500;", None, "no reader-links"),
    "reading on puts them away": (read + "key:x:124;wait:900;", None, "no reader-links"),
    "reading back doesn't bring them back": (read + "key:x:124;wait:900;key:x:123;wait:900;", None, "no reader-links"),
    "a jump does": (read + "key:x:124;wait:900;key:0:29;wait:900;wait-for:reader-links:200;", None, None),
    "reading on puts the question away too": ("wait:600;key:c:8;wait-for:offer:5000;key:x:124;wait:900;", None, "no offer"),
    "a menu keeps them": (read + "press:reader-links;wait:6500;wait-for:reader-menu:200;", None, None),
}
lab = look.Lab(app, {})
ids = {name.split()[0].lower(): id for name, id in lab.series.items()} | {"north": next(id for name, id in lab.series.items() if name.startswith("North"))}
wrong = []
try:
    with tempfile.TemporaryDirectory() as out:
        for name, (steps, on, says) in checks.items():
            gone = says[3:] if (says or "").startswith("no ") else ""
            if gone: steps += f"wait-for:{gone}:200;"
            missed = lab.shoot(out + "/shot", "1120", "light", steps.format(**ids))
            told = json.loads(Path(out + "/shot.json").read_text())
            ok = missed == ([f"wait-for:{gone}:200"] if gone else []) and (on is None or told["focused_test_id"] == on.format(**ids)) and (gone or says is None or says in told["texts"])
            print("ok  " if ok else "NOT ", name, "" if ok else (missed, told["focused_test_id"]))
            if not ok: wrong.append(name)
finally:
    lab.close()
sys.exit(bool(wrong))
