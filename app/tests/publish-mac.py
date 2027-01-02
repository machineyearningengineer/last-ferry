"""Publishes from the real Mac app on one throwaway shelf, and reads it from the link in the app on two others. Never touches a real library.
node app/build.mjs mac first, then: python3 app/tests/publish-mac.py OUT [app]. WIDE=420 takes the pictures as narrow as the window goes, and SCHEME=dark in the dark.
It doesn't press the system's own folder panel. The folder that would be chosen there is written down for the app instead."""
import functools, http.server, json, os, subprocess, sys, threading, zlib
from pathlib import Path
import look

here = Path(__file__).parent.parent
out = Path(sys.argv[1]).resolve(); out.mkdir(parents=True, exist_ok=True)
app = sys.argv[2] if len(sys.argv) > 2 else str(here / ".exact/build/macos/Ferry.app")
wide, scheme = os.environ.get("WIDE", "1120"), os.environ.get("SCHEME", "light")
wrong = []

def check(what, ok, more=""):
    print("ok  " if ok else "NOT ", what, "" if ok else more, flush=True)
    if not ok: wrong.append(what)

class Shelf(look.Lab):
    def seen(self, name, steps, *says):
        """A picture of the app after these steps, and whether it says all of this."""
        file = f"{out}/{name}-{wide}-{scheme}"; missed = self.shoot(file, wide, scheme, steps)
        try: texts = json.loads(Path(file + ".json").read_text())["texts"]
        except OSError: texts = []
        gone = [s for s in says if not any(s in t for t in texts)]
        check(name, missed == [] and not gone, (missed, gone, texts[-40:]))
    def chosen(self, folder):
        """What the folder panel would have kept."""
        folder.mkdir(exist_ok=True)
        at = Path(self.home, "Library/Application Support/page.lastferry.app"); at.mkdir(parents=True, exist_ok=True)
        code = "import Foundation; let a = CommandLine.arguments; try! URL(fileURLWithPath: a[1], isDirectory: true).bookmarkData().write(to: URL(fileURLWithPath: a[2]))"
        subprocess.run(["swift", "-e", code, str(folder), str(at / "ferry-published")], check=True)
    def chapter(self, title, n, photo=b""):
        to = Path(self.home, "Comics", title, f"Chapter {n}"); to.mkdir(parents=True)
        for page in range(1, 4): (to / f"{page}.png").write_bytes((lambda p: p[:33] + photo + p[33:])(look.picture(f"{title}{n}{page}", 120, 176)))
        self.cli("look")
    def id(self, title): return next(s["id"] for s in self.cli("series")["series"] if s["title"] == title)
    def me(self, *more): return json.loads(subprocess.run([look.BIN, "profile", self.home + "/Comics", *more, "--data", self.data, "--json"], env=self.env, text=True, capture_output=True, check=True).stdout)
    def open(self, title):
        """A comic with one chapter opens as a book, so its page is a step further."""
        one = next(s for s in self.cli("series")["series"] if s["title"] == title); id = one["id"]
        to = f"contextmenu:series-{id};wait-for:about-it:4000;press:about-it;wait-for:details-all:5000;wait:500;press:details-all;" if one["chapters"] == 1 else f"press:series-{id};"
        return f"wait-for:series-{id}:6000;{to}wait-for:chapters:6000;wait:600;"

ann, ben, eve = [Shelf(app, {}) for _ in range(3)]
site, folder = Path(os.path.realpath(ann.dir.name), "site"), Path(ann.home, "For the web")
class Host(http.server.SimpleHTTPRequestHandler):
    """As plain as web hosts come."""
    def __init__(self, *a): super().__init__(*a, directory=str(site))
    def log_message(self, *a): pass
host = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Host); threading.Thread(target=host.serve_forever, daemon=True).start()
address = lambda to: f"http://127.0.0.1:{host.server_port}/{to}/"
def upload(frm, to):
    """The host keeps whatever is in the folder from now on."""
    (site / to).parent.mkdir(parents=True, exist_ok=True); (site / to).symlink_to(frm)
sheet = "press:whole;wait:500;press:series-publish;wait-for:publish:5000;wait:1200;"
go = "press:publish-go;wait-for:published:20000;wait:1500;"
paste = lambda link: f"press:new;wait:400;press:copy;wait-for:link:4000;type:link:{link};wait:500;press:copy-go;wait:7000;"
try:
    for n in (1, 2, 3): ann.chapter("Low Tide", n)
    ann.chapter("Night Boat", 1); eve.chapter("Other Sea", 1)
    tide = ann.open("Low Tide") + sheet; me = "press:publish-me;wait-for:me:5000;wait:1200;"
    ann.seen("01-first", tide, "Choose the name you publish under", "Choose an empty folder to publish to", "you can’t take it back")
    ann.seen("02-profile-new", tide + me, "Save the spare code")
    ann.seen("03-profile-saved", tide + me + "type:me-name:Ann Lee;wait:200;type:me-about:Comics about the sea;wait:200;type:me-links:https://example.org/ann;wait:200;press:me-save;wait:2500;", "Published by Ann Lee")
    ann.chosen(folder)
    ann.seen("04-typing", tide + "type:publish-people:Ann ;wait:1500;type:publish-lang:Scotz;wait:1500;", "To the folder “For the web”", "Made by")
    check("looking wrote nothing", not any(folder.iterdir()))
    ann.seen("05-published", tide + "type:publish-people:Ann Lee;wait:200;type:publish-lang:English;wait:1500;" + go, "3 chapters of Low Tide", "Then say its address here")
    ann.chapter("Low Tide", 4)
    ann.seen("06-next-chapter", tide, "3 chapters already published", "Publish 1 chapter")
    ann.seen("07-wrong-address", tide + go + f"type:published-at:{address('nowhere')};wait:300;press:published-check;wait:4000;", "1 chapter of Low Tide")
    ann.chapter("Low Tide", 5); upload(folder, "comics/ann")
    ann.seen("08-link", tide + go + f"press:published-moved;wait:300;type:published-at:{address('comics/ann')};wait:300;press:published-check;wait:4000;", "Ferry can read it there. Send this link.")
    link = ann.me()["link"]
    ann.seen("09-profile", tide + me, "Your key starts")
    ann.seen("10-nothing-new", tide, "Nothing new to publish")
    # A chapter of photos says so first. Left out, it stays out the next time too.
    taken = b"eXIf" + b"MM\0*\0\0\0\x08\0\0\0\0\0\0"
    ann.chapter("Low Tide", 6); ann.chapter("Low Tide", 7, (len(taken) - 4).to_bytes(4, "big") + taken + zlib.crc32(taken).to_bytes(4, "big"))
    ann.seen("13-photos", tide, "3 pages hold details a camera or an app added", "Publish 2 chapters")
    photos = ann.cli("publish", ann.id("Low Tide"))["chapters"][-1]
    ann.seen("14-left-out", tide + f"press:publish-{photos['line']} {photos['same']};wait:1500;" + go, "1 chapter of Low Tide")
    ann.seen("15-still-out", tide, "Nothing new to publish")
    check("it's still left out", [c["state"] for c in ann.cli("publish", ann.id("Low Tide"))["chapters"]] == ["published"] * 6 + ["left"])
    check("its photos never reached the folder", not any(b"eXIf" in f.read_bytes() for f in folder.rglob("*") if f.is_file()))
    # One that's changed has a switch too. Off, it stays off after a publish that failed and once the sheet was closed, and the one published before stays.
    six = next(c for c in ann.cli("publish", ann.id("Low Tide"))["chapters"] if c["title"] == "Chapter 6")
    page = Path(ann.home, "Comics/Low Tide/Chapter 6/1.png"); page.write_bytes(look.picture("redrawn", 120, 176)); ann.cli("look")
    now = lambda: next(c for c in ann.cli("publish", ann.id("Low Tide"))["chapters"] if c["title"] == "Chapter 6")
    off = f"press:publish-{now()['line']} {now()['same']};wait:1500;"; shut = "press:close;wait:800;" + sheet
    ann.seen("16-changed", tide, "Changed since you published it", "Publish 1 chapter")
    ann.seen("17-closed-and-opened", tide + off + shut, "Changed, and the one you published stays", "Nothing new to publish")
    ann.chapter("Low Tide", 8); f = folder / "f"; f.chmod(0o500)
    try:
        ann.seen("18-says-why", tide + "press:publish-go;wait:4000;", "Changed, and the one you published stays", "Publish 1 chapter", "Ferry isn’t allowed to write to that folder")
        ann.seen("18-failed", tide + "press:publish-go;wait:4000;" + shut, "Changed, and the one you published stays", "Publish 1 chapter")
    finally: f.chmod(0o700)
    check("nothing went while the folder couldn't be written to", now()["state"] == "left" and ann.cli("publish", ann.id("Low Tide"))["ready"] == 1)
    ann.seen("19-after-it-failed", tide + go, "1 chapter of Low Tide")
    check("the changed page never reached the folder", not any(f.read_bytes() == page.read_bytes() for f in folder.rglob("*") if f.is_file()) and now()["state"] == "left" and six["state"] == "published")
    # Somebody else, with only the link.
    ben.seen("20-pasted", paste(link))
    check("the other shelf has all of it", any(s["title"] == "Low Tide" for s in ben.cli("series")["series"]))
    read = ben.open("Low Tide"); ben.seen("21-series", read, "Published by Ann Lee, key "); ben.seen("22-publisher", read + "press:made-by;wait:2500;", "Ann Lee", "Key ", "Comics about the sea", "https://example.org/ann", "On your shelf")
    ben.seen("23-not-theirs", read + sheet, "It was published by “Ann Lee”")
    # A second series reaches them by the same link.
    boat = ann.open("Night Boat") + sheet; ann.seen("12-second-series", boat + go, "1 chapter of Night Boat")
    ben.seen("24-get-more", read + "press:made-by;wait:2500;press:publisher-get;wait:1200;press:copy-go;wait:6000;")
    ben.seen("25-everything", read + "press:made-by;wait:2500;", "Night Boat")
    # A third person with the same name.
    eve.me("--name", "Ann Lee"); eve.chosen(Path(eve.home, "Web")); eve.seen("30-same-name", eve.open("Other Sea") + sheet + go, "1 chapter of Other Sea")
    upload(Path(eve.home, "Web"), "twin"); eve.me("--at", address("twin")); ben.cli("copy", eve.me()["link"])
    ben.seen("31-two-with-one-name", read + "press:made-by;wait:2500;", "Somebody else has this name"); ben.seen("32-key-on-the-page", read, "Published by Ann Lee, key")
finally:
    host.shutdown()
    for lab in (ann, ben, eve): lab.close()
sys.exit(bool(wrong))
