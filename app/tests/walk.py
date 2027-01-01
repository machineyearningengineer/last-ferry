"""Presses things at random in the real Mac app, and fails if anything you can see can't be pressed, or Esc can't get you home.
python3 app/tests/walk.py [app] [seed…]. One seed walks one size, so a failure can be walked again with the seed it gives you.
Every window is behind everything else, with a made-up shelf and a home of its own. See Walk.m for what it does."""
import concurrent.futures, os, subprocess, sys, tempfile
from pathlib import Path
import look

HERE = Path(__file__).parent
SIZES = ["1120:740", "820:740", "420:740"]  # a wide window, one where the rails are drawers, and a phone's
ROUNDS = os.environ.get("WALK_ROUNDS", "60")

def walk(app, library, seed):
    lab = look.Lab(app, {})
    try:
        settings = tempfile.mkdtemp(dir=lab.dir.name)
        ran = subprocess.run(
            [lab.app + "/Contents/MacOS/Ferry", "--exact-background", "--exact-probe", settings + "/p.json", "--exact-settings-dir", settings, "--exact-script", f"resize:{SIZES[seed % 3]};"],
            env={**lab.env, "DYLD_INSERT_LIBRARIES": library, "WALK_SEED": str(seed), "WALK_ROUNDS": ROUNDS}, capture_output=True, text=True, timeout=400)
        return ran.returncode, ran.stdout.strip() or ran.stderr[-3000:]
    except subprocess.TimeoutExpired: return 1, "it didn’t finish in time"
    finally: lab.close()

def main():
    args = sys.argv[1:]
    app = args.pop(0) if args and not args[0].isdigit() else str(HERE.parent / ".exact/build/macos/Ferry.app")
    seeds = [int(a) for a in args] or range(6)
    with tempfile.TemporaryDirectory() as built:
        library = built + "/walk.dylib"
        subprocess.run(["clang", "-dynamiclib", "-fobjc-arc", "-Wall", "-Werror", "-framework", "AppKit", "-o", library, str(HERE / "Walk.m")], check=True)
        bad = 0
        with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("WALK_AT_ONCE", "3"))) as pool:
            for seed, (code, says) in zip(seeds, pool.map(lambda s: walk(app, library, s), seeds)):
                print(f"{'NOT' if code else 'ok '} seed {seed} at {SIZES[seed % 3].replace(':', '×')}: {says}", flush=True); bad += bool(code)
    sys.exit(bool(bad))

if __name__ == "__main__": main()
