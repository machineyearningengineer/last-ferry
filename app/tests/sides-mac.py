"""Goes to the side with the keys under each hand in the real Mac app, in a strip and in book pages, on a shelf that's thrown away.
node app/build.mjs mac first, then: python3 app/tests/sides-mac.py [app] [folder for pictures]"""
import json, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import look

here = Path(__file__).parent.parent
app = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else here / ".exact/build/macos/Ferry.app")
shots = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else None
lab = look.Lab(app, {})
about = '<?xml version="1.0"?><ComicInfo><Series>{}</Series><Number>{}</Number><Manga>YesAndRightToLeft</Manga></ComicInfo>'
code = dict(a=0, s=1, d=2, q=12, w=13, e=14, r=15, left=123, right=124)
def keys(names, gap=60): return "".join(f"key:{n if len(n) == 1 else 'x'}:{code[n]};wait:{gap};" for n in names.split())
# name: (comic, the keys, how long between them, where you are after: the chapter, and the page)
checks = {
    "strip: right is the next page": ("Strip", "right", 60, 1, 2),
    "strip: so is D": ("Strip", "d", 60, 1, 2),
    "strip: three go three, without waiting": ("Strip", "d d d", 60, 1, 4),
    "strip: A goes back one": ("Strip", "d d d a", 900, 1, 3),
    "strip: and so does left": ("Strip", "right right left", 900, 1, 2),
    "strip: on past the stop is the next chapter": ("Strip", "d d d d d d", 900, 2, 1),
    "strip: and on again is its second page": ("Strip", "d d d d d d d", 900, 2, 2),
    "strip: and back again is the last page": ("Strip", "d d d d d d a", 900, 1, 5),
    "strip: E is the next chapter": ("Strip", "e", 900, 2, 1),
    "strip: Q is the one before": ("Strip", "e q", 2500, 1, None),
    "strip left: A goes on": ("Strip Left", "a a", 900, 1, 3),
    "strip left: D goes back": ("Strip Left", "left left d", 900, 1, 2),
    "strip left: Q is the next chapter": ("Strip Left", "q", 900, 2, 1),
    "pages: E is the next chapter": ("Pages", "e", 900, 2, 1),
    "pages left: Q is the next chapter": ("Pages Left", "q", 900, 2, 1),
    "pages: D goes on": ("Pages", "d", 900, 1, 3),
    "pages: so does right": ("Pages", "right", 900, 1, 3),
    "pages: A goes back": ("Pages", "d d a", 900, 1, 3),
    "pages left: A goes on": ("Pages Left", "a", 900, 1, 3),
    "pages left: so does left": ("Pages Left", "left", 900, 1, 3),
    "pages left: D goes back": ("Pages Left", "a a d", 900, 1, 3),
}
# Each has a comic of its own, because your place in one is kept. The ones that go left say so themselves, and a strip is one by its shape.
shared = {tall: [look.picture(f"{tall}{n}", 300, tall) for n in range(2, 6)] for tall in (660, 450)}
def comic(title, kind):
    tall = 660 if kind.startswith("Strip") else 450
    for chapter in (1, 2):
        to = Path(lab.home, "Comics", title, f"Chapter {chapter}")
        to.mkdir(parents=True)
        for n, page in enumerate([look.picture(f"{title}{chapter}", 300, tall), *shared[tall]], 1): (to / f"{n}.png").write_bytes(page)
        if kind.endswith("Left"): (to / "ComicInfo.xml").write_text(about.format(title, chapter))
for name, (kind, *_) in checks.items(): comic(name.replace(":", ""), kind)
lab.cli("look")
ids = {s["title"]: s["id"] for s in lab.cli("series")["series"]}
def run(name, steps):
    kept = tempfile.mkdtemp(dir=shots or lab.dir.name, prefix=name.replace(":", "").replace(" ", "-") + ".")
    subprocess.run([lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-appearance", "light", "--exact-settings-dir", kept,
        "--exact-probe", f"{kept}/told.json", "--exact-snapshot-png", f"{kept}/shot.png", "--exact-exit-after-probe", "--exact-script", "resize:1120:800;wait:900;" + steps],
        env=lab.env, capture_output=True, timeout=80)
    return json.loads(Path(f"{kept}/told.json").read_text())
# What the controls say, and not what a page is called.
def placed(told): return [t for t in told["texts"] if re.fullmatch(r"\d+(–\d+)? of 5", t)]
# A new chapter opens with its controls showing. Anywhere else they've gone, and Return brings them back.
def one(check):
    name, (_, pressed, gap, chapter, page) = check
    told = run(name, f"press:series-{ids[name.replace(":", "")]};wait-for:chapters:4000;wait:600;press:begin;wait-for:reader-links:6000;wait:1500;" + keys(pressed, gap) + ("wait:1800;" if pressed in ("e", "q") else "wait:4300;key:x:36;wait:600;"))
    counts = placed(told)
    ok = f"Chapter {chapter}" in told["texts"] and (page is None or any(re.match(rf"{page}\b", t) for t in counts))
    return name, ok, counts, [t for t in told["texts"] if t.startswith("Chapter")]
wrong = []
def say(name, ok, *why):
    print("ok  " if ok else "NOT ", name, *(() if ok else why))
    if not ok: wrong.append(name)
try:
    # Each has a window of its own, so a few at once don't meet.
    with ThreadPoolExecutor(4) as several:
        # A letter in a field is only a letter.
        field = several.submit(run, "field", "key:/:44;wait:900;key:d:2;wait:200;key:e:14;wait:700;")
        for done in several.map(one, checks.items()): say(*done)
    told = field.result()
    say("a letter typed in a field is only a letter", told["focused_test_id"] == "search", told["focused_test_id"], told["texts"][:12])
finally:
    lab.close()
sys.exit(bool(wrong))
