"""Pictures of the screens around the reader, from a made-up shelf and a made-up catalogue. Never touches the real library.
look.py APP OUT [name…] takes every shot below, or only those whose name starts with one given. Several run at once."""
import colorsys, concurrent.futures, hashlib, http.server, io, json, os, re, struct, subprocess, sys, tempfile, threading, time, urllib.parse, zipfile, zlib
from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parents[2]
BIN = os.environ.get("BIN", str(HERE / "target/release/ferry"))
LONG = 40  # chapters in most of them

def picture(seed, w=300, h=440):
    """A cover: two colours, a sun and a horizon. The same name always gets the same one."""
    n = int(hashlib.sha256(seed.encode()).hexdigest(), 16)
    hue = n % 360 / 360
    rgb = lambda a, s, v: bytes(int(255 * c) for c in colorsys.hsv_to_rgb((hue + a) % 1, s, v))
    sky, sea, sun = rgb(0, .45, .85), rgb(.08, .65, .45), rgb(.5, .35, .98)
    cx, cy, r, line = w * (30 + n // 360 % 40) // 100, h * 38 // 100, w // 5, h * 62 // 100
    rows = []
    for y in range(h):
        base = sky if y < line else sea
        half = int(max(0, r * r - (y - cy) ** 2) ** .5) if y < line else 0
        rows.append(b"\0" + (base * (cx - half) + sun * (2 * half) + base * (w - cx - half) if half else base * w))
    k = lambda t, b: struct.pack(">I", len(b)) + t + b + struct.pack(">I", zlib.crc32(t + b))
    return b"\x89PNG\r\n\x1a\n" + k(b"IHDR", struct.pack(">2I5B", w, h, 8, 2, 0, 0, 0)) + k(b"IDAT", zlib.compress(b"".join(rows), 1)) + k(b"IEND", b"")

def comic(name):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as z:
        for n in range(1, 4): z.writestr(f"{n:03}.png", picture(f"{name} {n}", 600, 900))
    return out.getvalue()

POPULAR = ["The Lighthouse at the End of Winter", "Moth and Ember", "Salt", "A Very Long Title About Two Sisters Who Repair Clocks by the Sea", "Kestrel", "Paper Rivers", "Nine Lanterns", "The Quiet Engine", "Hollow Season", "Orchard Street"]
RECENT = ["Blue Hour", "Tidewater", "Small Gods of the Bus Stop", "Glasshouse", "Wren", "Second Moon", "Afterimage", "North by Night", "Umbra", "The Cartographer’s Daughter", "Fig and Thistle", "Static", "Low Tide", "Ten Thousand Stairs"]
slug = lambda t: hashlib.sha256(t.encode()).hexdigest()[:12]
WORKS = {slug(t): t for t in POPULAR + RECENT}

def catalogue(mode):
    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a): pass
        def do_GET(self):
            url = urllib.parse.urlsplit(self.path); p, q = url.path, urllib.parse.parse_qs(url.query); kind = "application/atom+xml"
            folder = lambda t, to: f'<entry><title>{escape(t)}</title><link rel="subsection" type="application/atom+xml;kind=navigation" href="{escape(to)}"/></entry>'
            work = lambda t: folder(t, f"/series/{slug(t)}?flow=rtl")
            feed = lambda t, body: f'<feed xmlns="http://www.w3.org/2005/Atom" xmlns:pse="http://vaemendis.net/opds-pse/ns"><title>{escape(t)}</title><author><name>Attic</name></author><link rel="search" type="application/atom+xml" href="/search?q={{searchTerms}}"/>{body}</feed>'.encode()
            if p in mode.get("down", ()): return self.send_error(502)
            if p in mode.get("once", ()): mode["once"].remove(p); return self.send_error(502)
            if m := re.match(r"/item/(\w+)-(\d+)/page/(\d+)", p): data, kind = picture(m[0], 600, 900), "image/png"
            elif p.endswith(".cbz"):
                slow = mode.get("trickle")
                if not slow: time.sleep(60); return  # always on its way
                data = comic(p); self.send_response(200); self.send_header("Content-Type", "application/x-cbz"); self.send_header("Content-Length", str(len(data))); self.end_headers()
                try:
                    for i in range(20): self.wfile.write(data[len(data) * i // 20:len(data) * (i + 1) // 20]); self.wfile.flush(); time.sleep(slow / 20)
                except OSError: pass
                return
            elif m := re.match(r"/series/(\w+)", p):
                n = 3 if WORKS[m[1]] == "Salt" else LONG
                data = feed(WORKS[m[1]], "".join(f'<entry><title>Chapter {c} · Lantern Scans{" · " + ["The First Night", "Harbour", "What the Tide Left"][c % 3] if c % 4 else ""}</title><link rel="http://opds-spec.org/acquisition" type="application/x-cbz" href="/item/{m[1]}-{c}/c.cbz"/><link rel="http://vaemendis.net/opds-pse/stream" type="image/png" href="/item/{m[1]}-{c}/page/{{pageNumber}}" pse:count="{18 + c % 7}"/></entry>' for c in range(1, n + 1)))
            elif p == "/popular": data = feed("Popular", "".join(map(work, POPULAR)))
            elif p == "/recent": data = feed("Recent", "".join(map(work, RECENT)))
            elif p == "/search":
                words = q.get("q", [""])[0].lower()
                data = feed("Attic", "".join(work(t) for t in POPULAR + RECENT if words in t.lower()))
            else: data = feed("Attic", folder("Popular", "/popular") + folder("Recent", "/recent"))
            try:
                self.send_response(200); self.send_header("Content-Type", kind); self.send_header("Content-Length", str(len(data))); self.end_headers(); self.wfile.write(data)
            except OSError: pass
    return Handler

def serve(mode, port=0):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), catalogue(mode)); server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server

SHELF = {"Harbour Lights": 24, "Northbound": 14, "Fathom": 5, "Little Boats": 3, "The Long Crossing": 9, "Umbra": 6}

LIST = {"Umbra": "3", "Blue Hour": "12", "Moth and Ember": "43", "Kestrel": "10.5", "Paper Rivers": "7", "Night Ferry": "118"}

class Lab:
    """A home of its own, with a shelf, a server and an app nobody else is using."""
    def __init__(self, app, mode):
        self.dir = tempfile.TemporaryDirectory(prefix="ferrylook."); d = os.path.realpath(self.dir.name)
        self.home, self.data, tmp = d + "/h", d + "/h/Library/Application Support/ferry", d + "/t"
        for x in (self.data, tmp): os.makedirs(x)
        for title, n in SHELF.items():
            for c in range(1, n + 1):
                to = Path(self.home, "Comics", title, f"Chapter {c}"); to.mkdir(parents=True)
                for page in range(1, 4): (to / f"{page}.png").write_bytes(picture(f"{title}{c if page > 1 else ''}{page}", 120, 176) if c > 1 else picture(title + str(page)))
        self.env = {**os.environ, "HOME": self.home, "CFFIXED_USER_HOME": self.home, "TMPDIR": tmp}
        self.app = d + "/Look.app"; subprocess.run(["ditto", app, self.app], check=True)
        self.name = name = "page.lastferry.look" + slug(d)
        for k in ("CFBundleIdentifier", "CFBundleName", "CFBundleDisplayName"): subprocess.run(["plutil", "-replace", k, "-string", name if k.endswith("Identifier") else "FerryLook", self.app + "/Contents/Info.plist"], check=True)
        subprocess.run(["codesign", "-fs", "-", self.app], check=True, capture_output=True)
        self.told = {}
        self.server = serve(mode); self.cli("look")
        self.at = self.cli("connect", "--name", "Attic", inp=f"http://127.0.0.1:{self.server.server_port}/\n")["at"]
        self.series = {s["title"]: s["id"] for s in self.cli("series")["series"]}
        chapters = lambda t: [w["release"] for w in self.cli("shelf", "--series", self.series[t])["works"]]
        north, fathom = chapters("Northbound"), chapters("Fathom")
        self.cli("read", north[3], "--upto"); self.cli("read", north[4], "--page", "2"); self.cli("read", fathom[1], "--page", "2")
    def cli(self, *x, inp=None):
        verb, *rest = x; at = [] if not rest or rest[0].startswith("--") else [rest.pop(0)]
        r = subprocess.run([BIN, verb, *at, self.home + "/Comics", *rest, "--data", self.data, "--json"], env=self.env, input=inp, text=True, capture_output=True)
        if r.returncode: raise RuntimeError(f"{x}: {r.stdout}{r.stderr}")
        return json.loads(r.stdout)
    def places(self):
        """The online series, and what you've read of two of them."""
        found = {}
        for f in self.cli("browse", "--at", self.at)["folders"]:
            found[f["title"]] = f["at"]
        for part in ("Popular", "Recent"):
            for f in self.cli("browse", "--at", found[part])["folders"]: found.setdefault(f["title"], f["at"])
        return found
    def began(self, told):
        """told: {series at: (title, {chapter: (page, done)})}, latest last."""
        chapters, when = {}, 788000000.0
        for at, (title, read) in told.items():
            books = self.cli("browse", "--at", at)["books"]
            for n, (page, done) in read.items():
                b = books[n - 1]; when += 60
                chapters[f"online/{at}/{b['book']}"] = dict(page=page, count=b["stream_pages"], done=done, marks=[], title=b["title"], series=title, when=when)
        homes = {at: dict(at=at, title=title) for at, (title, _) in told.items()}
        Path(self.data, "online.json").write_text(json.dumps(dict(version=1, chapters=chapters, ways={}, homes=homes)))
    def remembers(self, on):
        """Titles from another app. Two of them have a comic with the same name, and the rest have nothing here yet."""
        if on and not self.told:
            for title, upto in LIST.items(): self.told[title] = self.cli("remember", "--title", title, "--kind", "comic", "--state", "reading", "--upto", upto)["id"]
        elif not on:
            for id in self.told.values(): self.cli("remember", "--id", id, "--off")
            self.told = {}
    def shoot(self, out, size, scheme, steps):
        settings = tempfile.mkdtemp(dir=self.dir.name)  # so the list starts closed
        script = f"resize:{size}:800;wait:900;" + steps
        r = subprocess.run([self.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-appearance", scheme, "--exact-probe", out + ".json", "--exact-exit-after-probe", "--exact-settings-dir", settings, "--exact-snapshot-png", out + ".png", "--exact-script", script], env=self.env, capture_output=True, text=True, timeout=60)
        try: told = json.load(open(out + ".json"))
        except OSError: return r.stderr[-600:]
        return told["script"]["missed"]
    def close(self):
        self.server.shutdown(); self.dir.cleanup()
        # The system writes a few settings of its own for every app, outside the home it's given.
        subprocess.run(["defaults", "delete", self.name], capture_output=True)
        Path.home().joinpath("Library/Preferences", self.name + ".plist").unlink(missing_ok=True)

SCROLL = [60, 130, 200, 220, 240, 260, 900]
def shots(narrow=False):
    """name: (what the catalogue is doing, whether you've read anything online, steps). {x} is filled in for each lab."""
    front = "press:rail-open;wait-for:browse-source-{at}:3000;press:browse-source-{at};"; browse = front + "wait-for:there-{recent}:5000;press:there-{recent};"
    series = browse + "wait-for:there-{blue}:5000;press:there-{tide};wait-for:chapter-list:5000;wait:900;"
    local = "wait-for:series-{north}:4000;press:series-{north};wait-for:chapters:4000;wait:600;"
    sheet = lambda button, *more: "press:other;wait:400;press:" + button + ";wait:900;" + "".join(more)
    # Titles you brought in: where they are, how you find one, and what's asked when it might be this one.
    find = "press:rail-open;wait-for:view-reading:3000;press:view-reading;wait-for:series-story/{moth}:4000;wait:900;"
    umbra = "wait-for:series-{umbra}:4000;press:series-{umbra};wait-for:asks-story:4000;wait:600;"
    # These start before the app does, as they would if you'd quit it part of the way through.
    busy = {"trickle": 3, "queue": ["tide", "blue"]}; sheet_open = "wait:2500;press:arriving;wait:900;"
    hour = browse + "wait-for:there-{blue}:5000;press:there-{blue};wait-for:chapter-list:5000;wait:1200;"
    filters = "wait-for:filters:3000;wait:300;"
    tab = "press:rail-open;wait-for:tab-new:3000;press:tab-new;wait:900;"; pick = "press:search-open;wait:400;type:search:is:new;wait:1200;" if narrow else "type:search:is:new;wait:1200;"
    side = "wait-for:series-{north}:4000;press:beside;wait:900;"; pane = "wait-for:series-{north}:4000;press:series-{north};wait-for:chapters:4000;wait:600;press:beside-page;wait:900;press:beside-here;wait:1200;"
    return {
        # Every menu, and every sheet it opens. They're all one part, so one that looks different is wrong.
        "menu-new": ({}, True, "press:new;wait:600"), "menu-other": ({}, True, "press:other;wait:600"),
        "menu-progress": ({}, True, filters + "press:by-progress;wait:500"),
        # A tab of your own: choosing what's in it, naming it, and where it goes.
        "tab-new": ({}, True, tab), "tab-chosen": ({}, True, tab + pick), "tab-naming": ({}, True, tab + pick + "press:view-keep;wait:500;type:tab-name:Up next;wait:300"),
        "tab-kept": ({}, True, tab + pick + "press:view-keep;wait:500;type:tab-name:Up next;wait:200;press:tab-save;wait:1500"),
        "tab-edit": ({}, True, tab + pick + "press:view-keep;wait:500;type:tab-name:Up next;wait:200;press:tab-save;wait:1500;press:view-keep;wait:600"),
        "menu-series": ({}, True, local + "press:whole;wait:600"),
        "covers": ({}, True, local + "press:choose-cover;wait-for:cover-grid:4000;wait:600"),
        "menu-reader": ({}, True, local + "press:begin;wait-for:back:6000;wait:900;press:reader-links;wait:500"), "menu-how": ({}, True, local + "press:begin;wait-for:back:6000;wait:900;press:options;wait:700"),
        # A series' rating and tags, at rest and part of the way through a move.
        "tags-open": ({}, True, local + "press:tags-add;wait:700"), "tags-opening": ({}, True, local + "press:tags-add;wait:80"),
        "tags-long": ({}, True, local + "press:tags-add;wait:500;type:new-tag:Stories set in the far north in winter;wait:700"),
        "tags-typed": ({}, True, local + "press:tags-add;wait:500;type:new-tag:Winter;wait:300"), "tags-added": ({}, True, local + "press:tags-add;wait:400;type:new-tag:Winter;wait:200;submit:new-tag;wait:900;type:new-tag:By the sea;wait:200;submit:new-tag;wait:900"),
        "tags-held": ({}, True, local + "press:tags-add;wait:400;type:new-tag:Winter;wait:200;submit:new-tag;wait:900;press:tags-done;wait:400;press:tag-Winter;wait:600"),
        "rate-first": ({}, True, local + "press:rate-loved;wait:900"), "rate-moving": ({}, True, local + "press:rate-loved;wait:900;press:rate-no;wait:120"), "rate-moved": ({}, True, local + "press:rate-loved;wait:900;press:rate-no;wait:900"),
        "private": ({}, True, local + "press:whole;wait:500;press:keep-private;wait:1200"),
        "sheet-feedback": ({}, True, sheet("feedback-open")), "sheet-details": ({}, True, sheet("feedback-open", "press:feedback-more;wait:400")),
        "sheet-devices": ({}, True, sheet("devices-open")), "sheet-code": ({}, True, sheet("devices-open", "press:pair-code;wait:2000")),
        "sheet-invite": ({}, True, sheet("seen-open")), "sheet-guest": ({}, True, sheet("seen-open", "type:invite-name:Sam;wait:200;press:invite-go;wait:2000")), "sheet-apps": ({}, True, sheet("apps-open")), "sheet-password": ({}, True, sheet("apps-open", "type:app-name:Kobo;wait:200;press:app-go;wait:2000")), "sheet-page": ({}, True, local + "press:begin;wait-for:back:6000;wait:900;press:page-entry;wait:900"), "sheet-privacy": ({}, True, sheet("privacy-open")), "sheet-dress": ({}, True, sheet("dress-open")),
        "sheet-settings": ({}, True, sheet("settings-open")), "sheet-updates": ({}, True, sheet("updates-open")), "sheet-marks": ({}, True, sheet("marks")), "sheet-removed": ({}, True, sheet("removed-open")),
        "sheet-link": ({}, True, "press:new;wait:400;press:copy;wait:900"), "sheet-servers": ({}, True, "press:new;wait:400;press:servers-open;wait:900"),
        "sheet-import": ({}, True, "press:new;wait:400;press:add-another;wait:900"),
        "find-shelf": ({}, True, find), "find-all": ({}, True, "wait-for:series-{umbra}:4000;wait:900"),
        "find-nocopy": ({}, False, "press:rail-open;wait:700;type:search:is:nocopy;wait:1800"),
        "find-search": ({}, False, "type:search:moth;wait:1500"),
        "find-flow": ({}, False, "press:rail-open;wait-for:view-reading:3000;press:view-reading;wait:1800"), "find-spines": ({}, False, find), "find-list": ({}, False, find), "find-title": ({}, False, find + "press:series-story/{moth};wait:900"),
        "find-pick": ({}, False, find + "press:series-story/{moth};wait:900;type:linked-find:light;wait:1200"),
        "find-server": ({}, False, find + "press:series-story/{moth};wait:900;press:find-on-{at};wait-for:there-{ember}:5000;wait:900"),
        "find-ask": ({}, False, umbra), "find-yes": ({}, False, umbra + "press:is-story;wait:1500"),
        "find-link": ({}, False, umbra + "press:is-story;wait:1200;press:whole;wait:500;press:series-linked;wait:900"),
        "find-on": ({}, False, "wait-for:series-{umbra}:4000;press:series-{umbra};wait-for:chapters:4000;wait:500;press:whole;wait:500;press:series-linked;wait:900;press:find-on-{at};wait:1800"),
        "find-ask-there": ({}, False, hour), "find-yes-there": ({}, False, hour + "press:is-story;wait:2000"),
        "shelf": ({}, True, "wait:900"),
        **{shape: ({}, True, "wait:1200") for shape in ("list", "flow", "spines")},
        "browse": ({}, False, browse + "wait-for:there-{blue}:5000;wait:1200"),
        "front": ({}, False, front + "wait-for:there-{recent}:5000;wait:900"),
        "down": ({"down": ["/", "/popular", "/recent"]}, False, front + "wait:1500"),
        "again": ({"once": ["/recent"]}, False, browse + "wait-for:there-again:5000;press:there-again;wait-for:there-{blue}:5000;wait:1200"),
        "search": ({}, False, browse + "wait-for:there-{blue}:5000;type:seek-there:moon;wait:300;submit:seek-there;wait:1800"),
        "nothing": ({}, False, browse + "wait-for:there-{blue}:5000;type:seek-there:zzz;wait:300;submit:seek-there;wait:1800"),
        # Downloads: one part of the way, one waiting behind it, all of them, stopped, paused, and the list they're all in.
        "getting": ({"trickle": 12}, False, series + "press:{one};wait:4500"), "getting-next": ({"trickle": 12}, False, series + "press:{one};wait:300;press:{two};wait:4500"),
        "getting-all": ({"trickle": 2}, False, series + "press:keep-all;wait:6000"), "getting-stopped": ({"trickle": 2}, False, series + "press:keep-all;wait:6000;press:way-all;wait:1500"),
        "downloads": (busy, False, sheet_open), "downloads-held": (busy, False, sheet_open + "press:hush-all;wait:900"), "downloads-one": ({**busy, "queue": ["blue"]}, False, sheet_open),
        "downloads-none": ({}, False, sheet_open), "downloads-ending": ({"trickle": 1, "queue": ["blue"], "only": True}, False, sheet_open + "wait:6000"), "downloads-shelf": (busy, False, "wait:3000"),
        "series": ({}, False, series), "started": ({}, True, series),
        **{f"started-{y}": ({}, True, series + f"scroll:chapter-list:{y};wait:500") for y in SCROLL},
        # Beside the page: the list of what can go there, part of the shelf, a series, a chapter, and all of it on the other side.
        **{f"pane-{n}": ({}, True, (more if more.startswith("wait-for") else side + more)) for n, more in {
            "choose": "", "shelf": "press:beside-all;wait:1500", "series": pane, "read": pane + "press:pane-begin;wait:2500", "left": pane + "press:pane-swap;wait:900", "read-left": pane + "press:pane-begin;wait:2500;press:pane-swap;wait:900",
            "name": "press:beside-all;wait:1500;press:pane-name;wait:900", "from": "press:beside-all;wait:1500;press:beside-{umbra};wait:1200", "stars": "press:beside-stars;wait:900", "notes": "press:beside-notes;wait:900", "downloads": "press:beside-downloads;wait:900",
            "over": pane + "press:pane-begin;wait:2500;press:pane-back;wait:900", "menu": "press:beside-all;wait:1500;contextmenu:beside-{umbra};wait:900", "sheet": "press:beside-all;wait:1500;press:other;wait:400;press:settings-open;wait:900", "alone": "wait-for:series-{north}:4000;press:series-{north};wait-for:chapters:4000;wait:600;press:begin;wait-for:back:6000;wait:900;", "opened": "wait-for:series-{north}:4000;press:series-{north};wait-for:chapters:4000;wait:600;press:begin;wait-for:beside-reader:6000;wait:900;press:beside-reader;wait:1500", "button": "wait-for:series-{north}:4000;press:series-{north};wait-for:chapters:4000;wait:600;press:begin;wait-for:beside-reader:6000;wait:900;press:beside-reader;wait:900;press:beside-all;wait:1500;press:pane-name;wait:600", "two": pane + "press:pane-begin;wait:2500;press:begin;wait:5000"}.items()},
        "there-side": ({}, True, browse + "wait:2500;press:beside-there;wait:900;press:beside-all;wait:1500"),
        "local": ({}, False, local), **{f"local-{y}": ({}, False, local + f"scroll:chapters:{y};wait:500") for y in SCROLL},
    }

def main():
    app, out, *only = sys.argv[1:]
    out = os.path.abspath(out); Path(out).parent.mkdir(parents=True, exist_ok=True)
    sizes, schemes = os.environ.get("SIZES", "1120 700").split(), os.environ.get("SCHEMES", "light dark").split()
    work = [(n, *s, size, scheme) for size in sizes for n, s in shots(int(size) < 1000).items() for scheme in schemes if not only or any(n == o or (o.endswith("*") and n.startswith(o[:-1])) for o in only)]
    lock, missed = threading.Lock(), 0
    def worker():
        while work and once(): pass  # what one picture downloaded isn't there for the next
    def once():
        nonlocal missed
        mode = {}; lab = Lab(app, mode)
        try:
            where = lab.places()
            ids = dict(first=lab.cli("browse", "--at", where["Blue Hour"])["books"][0]["book"], at=lab.at, tide=where["Tidewater"], blue=where["Blue Hour"], recent=where["Recent"], north=lab.series["Northbound"], umbra=lab.series["Umbra"], ember=where["Moth and Ember"], **{n: "keep-" + b["book"] for n, b in zip(("one", "two"), lab.cli("browse", "--at", where["Tidewater"])["books"][1:3])})
            while True:
                with lock:
                    if not work: return False
                    name, doing, read, steps, size, scheme = work.pop(0)
                lab.cli("restyle", "--shelf", name.removeprefix("find-") if name.endswith(("list", "flow", "spines")) else "grid")
                mode.clear(); mode.update({k: list(v) if isinstance(v, list) else v for k, v in doing.items()})
                lab.began({where["Blue Hour"]: ("Blue Hour", {1: (19, True), 2: (3, False)}), where["Tidewater"]: ("Tidewater", {1: (19, True), 2: (20, True), 3: (7, False)})} if read else {})
                lab.remembers(False); lab.remembers(name.startswith("find-"))
                for one in mode.get("queue", []): lab.cli("keep", ids[one], *(["--book", ids["first"]] if mode.get("only") else []), "--later")
                bad = lab.shoot(f"{out}-{name}-{size}-{scheme}", size, scheme, steps.format(**ids, moth=lab.told.get("Moth and Ember", "")))
                with lock:
                    missed += bool(bad); print(name, size, scheme, "missed " + str(bad) if bad else "ok", flush=True)
                if doing.get("trickle"): return True
        finally: lab.close()
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        for f in [pool.submit(worker) for _ in range(min(6, len(work)))]: f.result()
    sys.exit(bool(missed))

if __name__ == "__main__": main()
