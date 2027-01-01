"""Changes keys in the real Mac app, on a shelf that's thrown away. node app/build.mjs mac first, then:
python3 app/tests/change-mac.py [app] [folder to keep the pictures in]"""
import concurrent.futures, json, sys, tempfile
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = sys.argv[1] if len(sys.argv) > 1 else str(here / ".exact/build/macos/Ferry.app")
opened = "wait:900;key:?:44;wait:900;"
def change(cap, *keys): return f"press:change-{cap};wait:300;" + "".join(f"key:{k};wait:400;" for k in keys)
shut = "key:x:53;wait:900;"
# name: (steps, whether the last thing it waits for should be there)
checks = {
    "a free key": (opened + change("home-filter-0", "y:16") + shut + "key:y:16;wait:700;wait-for:by-progress:50;", False),
    "the old one does nothing": (opened + change("home-filter-0", "y:16") + shut + "key:f:3;wait:700;wait-for:by-progress:50;", True),
    "a key that's taken asks": (opened + change("read-how-0", "n:45") + "wait-for:key-take:50;", True),
    "and swaps them": (opened + change("read-how-0", "n:45") + "press:key-take;wait:400;" + shut + "key:c:8;wait-for:reader-links:5000;wait:900;key:n:45;wait:900;wait-for:how:50;", True),
    "or leaves them": (opened + change("read-how-0", "n:45") + "press:key-keep;wait:400;wait-for:key-ask:50;", False),
    "Escape stops changing, and the list stays": (opened + change("read-how-0", "x:53") + "wait-for:key-list:50;", True),
    "and nothing's being asked": (opened + change("read-how-0", "x:53") + "wait-for:key-ask:50;", False),
    "numbers stay put": (opened + change("read-how-0", "4:21") + "wait-for:key-take:50;", False),
    "a key with none gets one": (opened + change("home-rail-0", "y:16") + shut + "key:y:16;wait:900;wait-for:view-all:50;", True),
    "emptied": (opened + change("home-filter-0", "x:51") + shut + "key:f:3;wait:700;wait-for:by-progress:50;", True),
    "all put back": (opened + change("home-filter-0", "y:16") + "press:keys-usual;wait:400;" + shut + "key:f:3;wait:700;wait-for:by-progress:50;", False),
}
lab = look.Lab(app, {})
def one(out, n, name):
    steps, there = checks[name]
    missed = lab.shoot(f"{out}/{n}", "1120", "light", steps)
    last = steps.rstrip(";").split(";")[-1]
    return name, missed == ([] if there else [last]), missed
try:
    with tempfile.TemporaryDirectory() as made, concurrent.futures.ThreadPoolExecutor(3) as some:
        out = sys.argv[2] if len(sys.argv) > 2 else made
        said = list(some.map(lambda x: one(out, *x), enumerate(checks)))
finally:
    lab.close()
for name, ok, why in said: print("ok  " if ok else "NOT ", name, "" if ok else why)
sys.exit(any(not ok for _, ok, _ in said))
