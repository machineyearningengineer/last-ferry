"""A series with many chapters opens at once, on a server and on the shelf, and scrolls. long.py APP [chapters…]
The time is from pressing it to its first chapter being there. Anything over LIMIT seconds fails."""
import os, sys, json, time, subprocess, tempfile
sys.path.insert(0, os.path.dirname(__file__)); import look
LIMIT = 1.5
def main():
    app, *many = sys.argv[1:]; bad = False
    for n in map(int, many or ["40", "600"]):
        look.LONG = look.SHELF["Harbour Lights"] = n; lab = look.Lab(app, {})
        try:
            where = lab.places(); began = {where["Tidewater"]: ("Tidewater", {i: (20, True) for i in range(1, n // 2)})}
            first = lab.cli("browse", "--at", where["Tidewater"])["books"][0]["book"]
            shelf = lab.series["Harbour Lights"]
            def took(name, before, press, seen, rows):
                nonlocal bad
                out, times = lab.dir.name + "/shot", []
                for more in ("wait:1", f"{press};wait-for:{seen}:5000;wait:1", f"{press};wait-for:{seen}:5000;" + "".join(f"scroll:{rows}:{y};wait:16;" for y in range(200, 6200, 200))):
                    t = time.time(); missed = lab.shoot(out, "1120", "light", before + more); times.append(time.time() - t)
                    bad |= bool(missed)
                    if missed: print("missed", missed)
                opened, scrolled = times[1] - times[0], times[2] - times[1]
                bad |= opened > LIMIT or scrolled > LIMIT * 2
                print(f"{n} chapters, {name}: opened {opened:.2f}s, 30 scrolls {scrolled:.2f}s", flush=True)
            browse = f"press:rail-open;wait-for:browse-source-{lab.at}:3000;press:browse-source-{lab.at};wait-for:there-{where['Blue Hour']}:5000;wait:600;"
            for name, told in (("new", {}), ("half read", began)):
                lab.began(told); took(name, browse, f"press:there-{where['Tidewater']}", f"stream-{first}", "chapter-list")
            took("on the shelf", f"wait-for:series-{shelf}:4000;wait:300;", f"press:series-{shelf}", "chapters", "chapters")
        finally: lab.close()
    sys.exit(bad)
main()
