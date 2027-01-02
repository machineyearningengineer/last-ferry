"""The line of keys that comes when you stop, on a shelf that's thrown away. node app/build.mjs mac first, then:
python3 app/tests/hints-mac.py [app] [folder to keep the pictures in]"""
import concurrent.futures, json, sys, tempfile
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = sys.argv[1] if len(sys.argv) > 1 else str(here / ".exact/build/macos/Ferry.app")
down, right = "key:x:125;wait:300;", "key:x:124;wait:300;"
read = "wait:600;key:c:8;wait-for:reader-links:5000;press:offer-page;wait:300;"
# name: (steps, whether the line's there, a word in it, or with ! one that isn't)
checks = {
    "nothing until you use a key": ("wait:2500;", False, None),
    "it comes when you stop": ("wait:900;" + down + "wait:1500;", True, "open"),
    "the next key puts it away": ("wait:900;" + down + "wait:1500;" + right, False, None),
    "and it's been said, so it stays away": ("wait:900;" + down + "wait:1500;" + right + "wait:1500;", False, None),
    "a series has its own": ("wait:900;press:series-{north};wait-for:chapters:4000;wait:500;" + down + "wait:1500;", True, "carry on"),
    "not while you search": ("wait:900;key:/:44;wait:2000;", False, None),
    "a key you emptied isn't offered": ("wait:900;key:?:44;wait:900;press:change-read-how-0;wait:300;key:x:51;wait:400;key:x:53;wait:900;" + read + "key:b:11;wait:1500;", True, "!how it reads"),
    "not over a menu": ("wait:900;key:o:31;wait:2000;", False, None),
    "in a book it's there with the controls": (read + "key:b:11;wait:1500;", True, "next chapter"),
    "and gone with them": (read + "key:b:11;wait:1500;" + right + "wait:700;", False, None),
}
lab = look.Lab(app, {})
north = next(id for name, id in lab.series.items() if name.startswith("North"))
def one(out, n, name):
    steps, there, word = checks[name]
    missed = lab.shoot(f"{out}/{n}", "1120", "light", steps.format(north=north) + "wait-for:hints:50;")
    told = json.loads(Path(f"{out}/{n}.json").read_text())
    return name, missed == ([] if there else ["wait-for:hints:50"]) and (word is None or (word.strip("!") in told["texts"]) != word.startswith("!")), (missed, told["texts"][-8:])
try:
    with tempfile.TemporaryDirectory() as made, concurrent.futures.ThreadPoolExecutor(3) as some:
        out = sys.argv[2] if len(sys.argv) > 2 else made
        said = list(some.map(lambda x: one(out, *x), enumerate(checks)))
finally:
    lab.close()
for name, ok, why in said: print("ok  " if ok else "NOT ", name, "" if ok else why)
sys.exit(any(not ok for _, ok, _ in said))
