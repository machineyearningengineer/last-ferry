#!/bin/sh
# Run after the Mac build, or name an app. Exercise real AppKit key events in a disposable shelf.
set -eu
app=$(cd "${1:-$(dirname "$0")/../.exact/build/macos/Ferry.app}" && pwd)
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
bundle="$work/Ferry.app"
ditto "$app" "$bundle"
start='resize:1120:740;wait:1700;press:aboard;wait-for:first-look:4000;wait:1100;press:first-look;wait-for:other:4000;wait:400;press:other;wait:300;press:dress-open;wait-for:theme-Paper:3000;wait:400'
check() {
  home="$work/$1"
  mkdir "$home"
  plutil -replace CFBundleIdentifier -string "page.lastferry.preview$$.$1" "$bundle/Contents/Info.plist"
  codesign -fs - "$bundle"
  HOME="$home" CFFIXED_USER_HOME="$home" "$bundle/Contents/MacOS/Ferry" --exact-background \
    --exact-probe "$home/probe.json" --exact-snapshot-png "$home/shot.png" --exact-exit-after-probe --exact-script "$start;$2;wait:700"
  sips -s format bmp "$home/shot.png" --out "$home/shot.bmp" >/dev/null
  python3 - "$home" "$1" "$3" <<'PY'
import json, struct, sys
from pathlib import Path
home, name, wanted = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
probe = json.loads((home/'probe.json').read_text())
assert not probe['script']['missed'], probe['script']['missed']
saved = list(home.rglob('look.json'))
assert len(saved) == 1 and json.loads(saved[0].read_text())['wearing'] == wanted, saved
# The menu stays up until you close it, and the shelf beside it isn't covered or dimmed: its far corner is the theme's own page.
assert ('Under a cover' in probe['texts']) == (name != 'close'), probe['texts']
raw = (home/'shot.bmp').read_bytes()
start, (wide, tall), deep = struct.unpack_from('<I', raw, 10)[0], struct.unpack_from('<ii', raw, 18), struct.unpack_from('<H', raw, 28)[0] // 8
line = (wide * deep + 3) // 4 * 4
y = 20 if tall > 0 else -tall - 21
b, g, r = raw[(at := start + y * line + 20 * deep):at + 3]
page = next(t for t in json.loads(Path('../site/look/themes.json').read_text()) if t['name'] == wanted)
sides = [tuple(bytes.fromhex(page[s]['bg'].lstrip('#'))) for s in ('light', 'dark')]
assert any(all(abs(x - y) < 14 for x, y in zip((r, g, b), s)) for s in sides), ((r, g, b), sides)
print('ok  theme', name)
PY
}
check choose 'press:theme-Paper' Paper
check last 'press:theme-Paper;press:theme-Dusk;press:theme-Kelp' Kelp
check close 'press:theme-Paper;wait:300;key:x:53' Paper
check two 'press:theme-Chart' Chart
