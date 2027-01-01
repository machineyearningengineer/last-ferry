"""Goes round the parts of the window with Tab, on a shelf that's thrown away. node app/build.mjs mac first, then:
python3 app/tests/tab-mac.py [app]"""
import concurrent.futures, json, sys, tempfile
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = sys.argv[1] if len(sys.argv) > 1 else str(here / ".exact/build/macos/Ferry.app")
code = dict(tab=48, up=126, down=125, left=123, right=124)
def keys(*names): return "".join((f"key:x:{code[n]};" if n in code else f"key:{n}:200;") + "wait:300;" for n in names)
rail = "wait:900;press:rail-open;wait:800;"
series = "wait-for:series-{north}:4000;press:series-{north};wait-for:chapters:4000;wait:600;"
# name: (steps, what the keyboard is on at the end)
checks = {
    "Tab begins on the page": ("wait:900;" + keys("tab"), "series-{fathom}"),
    "one Tab is the bar": ("wait:900;" + keys("tab", "tab"), "rail-open"),
    "another comes back to your place": ("wait:900;" + keys("tab", "right", "right", "tab", "tab"), "series-{north}"),
    "the bar keeps its place too": ("wait:900;" + keys("tab", "tab", "right", "right", "tab", "tab"), "arriving"),
    "along the bar stays in its row": ("wait:900;" + keys("tab", "tab", "right"), "filter-open"),
    "the sidebar is one part": (rail + keys("tab", "tab", "tab"), "view-all"),
    "and the page is next to it": (rail + keys("tab", "tab", "tab", "down", "tab"), "series-{fathom}"),
    "and it keeps its place": (rail + keys("tab", "tab", "tab", "down", "down", "tab", "tab", "tab"), "view-new"),
    "what's open beside it is a part": ("wait:900;press:beside;wait:900;" + keys("tab", "tab", "tab"), "series-{fathom}"),
    "a series begins where you'd read": (series + keys("tab"), "begin"),
    "and comes back to it": (series + keys("tab", "tab", "tab"), "begin"),
    "a menu takes each thing in turn": ("wait:900;" + keys("o", "tab"), "notes"),
    "so does a sheet": ("wait:900;" + keys("o") + "press:settings-open;wait:900;" + keys("down", "tab", "tab"), "style-none"),
}
lab = look.Lab(app, {})
ids = {name.split()[0].lower(): id for name, id in lab.series.items()} | {"north": next(id for name, id in lab.series.items() if name.startswith("North"))}
def one(out, n, name):
    steps, on = checks[name]
    missed = lab.shoot(f"{out}/{n}", "1120", "light", steps.format(**ids))
    got = json.loads(Path(f"{out}/{n}.json").read_text())["focused_test_id"]
    return name, not missed and on is not None and got == on.format(**ids), (missed, got)
try:
    with tempfile.TemporaryDirectory() as out, concurrent.futures.ThreadPoolExecutor(3) as some:
        said = list(some.map(lambda x: one(out, *x), enumerate(checks)))
finally:
    lab.close()
for name, ok, why in said: print("ok  " if ok else "NOT ", name, "" if ok else why)
sys.exit(any(not ok for _, ok, _ in said))
