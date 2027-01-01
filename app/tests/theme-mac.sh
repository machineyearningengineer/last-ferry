#!/bin/sh
# Run after the Mac build, or name an app. Exercise real AppKit key events in a disposable shelf.
set -eu
app=$(cd "${1:-$(dirname "$0")/../.exact/build/macos/Ferry.app}" && pwd)
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
bundle="$work/Ferry.app"
ditto "$app" "$bundle"
start='resize:1120:740;wait:1700;press:aboard;wait-for:first-look:4000;wait:1100;press:first-look;wait-for:other:4000;wait:400;press:other;wait:300;press:dress-open;wait-for:theme-Paper:3000;wait:400;press:theme-Paper;wait-for:theme-keep:3000;wait:400'
check_preview() {
  home="$work/$1"
  mkdir "$home"
  plutil -replace CFBundleIdentifier -string "page.lastferry.preview$$.$1" "$bundle/Contents/Info.plist"
  codesign -fs - "$bundle"
  HOME="$home" CFFIXED_USER_HOME="$home" "$bundle/Contents/MacOS/Ferry" --exact-background \
    --exact-probe "$home/probe.json" --exact-snapshot-png "$home/shot.png" --exact-exit-after-probe --exact-script "$start;$2;wait:500"
  sips -s format bmp "$home/shot.png" --out "$home/shot.bmp" >/dev/null
  python3 - "$home" "$1" <<'PY'
import json, struct, sys
from pathlib import Path
home = Path(sys.argv[1])
probe = json.loads((home/'probe.json').read_text())
assert not probe['script']['missed'], probe['script']['missed']
texts = probe['texts']
saved = list(home.rglob('look.json'))
if sys.argv[2] == 'keep':
    assert len(saved) == 1 and json.loads(saved[0].read_text())['wearing'] == 'Paper', saved
else:
    assert not saved, saved
if sys.argv[2] == 'next':
    assert 'Kelp' in texts and 'Keep' in texts, texts
else:
    assert 'Keep' not in texts, texts
# The words are in the list above even when the shelf is painted over them, so look for Keep's yellow where the bar goes.
raw = (home/'shot.bmp').read_bytes()
start, (wide, tall), deep = struct.unpack_from('<I', raw, 10)[0], struct.unpack_from('<ii', raw, 18), struct.unpack_from('<H', raw, 28)[0] // 8
line, lit = (wide * deep + 3) // 4 * 4, 0
for up in range(0, abs(tall) // 6, 2):
    y = up if tall > 0 else -tall - 1 - up
    for x in range(wide // 2, wide * 2 // 3, 2):
        b, g, r = raw[(at := start + y * line + x * deep):at + 3]
        lit += r > 180 and g > 130 and b < 130 and r - b > 90
assert (lit > 2000) == (sys.argv[2] == 'next'), f'Keep shows {lit} yellow dots'
print('ok  theme', sys.argv[2])
PY
}
check_preview next 'key:x:124'
check_preview cancel 'key:x:53'
check_preview keep 'key:x:124;wait:120;key:x:123;wait:120;key:x:36;wait:500'
