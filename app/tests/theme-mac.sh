#!/bin/sh
# Run after the Mac build. Exercise real AppKit key events in a disposable shelf.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
bundle="$work/Ferry.app"
ditto .exact/build/macos/Ferry.app "$bundle"
start='resize:1120:740;wait:1700;press:aboard;wait-for:first-look:4000;wait:1100;press:first-look;wait-for:other:4000;wait:400;press:other;wait:300;press:dress-open;wait-for:theme-Paper:3000;wait:400;press:theme-Paper;wait-for:theme-keep:3000;wait:400'
check_preview() {
  home="$work/$1"
  mkdir "$home"
  plutil -replace CFBundleIdentifier -string "page.lastferry.preview$$.$1" "$bundle/Contents/Info.plist"
  codesign -fs - "$bundle"
  HOME="$home" CFFIXED_USER_HOME="$home" "$bundle/Contents/MacOS/Ferry" --exact-background \
    --exact-probe "$home/probe.json" --exact-exit-after-probe --exact-script "$start;$2;wait:500"
  python3 - "$home" "$1" <<'PY'
import json, sys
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
print('ok  theme', sys.argv[2])
PY
}
check_preview next 'key:x:124'
check_preview cancel 'key:x:53'
check_preview keep 'key:x:124;wait:120;key:x:123;wait:120;key:x:36;wait:500'
