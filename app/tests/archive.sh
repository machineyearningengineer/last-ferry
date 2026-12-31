#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
. tests/door.sh
set -- -swift-version 6 -F "$work" modules/ferry/apple/ArchiveComic.swift modules/ferry/apple/PDFComic.swift modules/ferry/apple/PageWords.swift tests/CheckArchive.swift
swiftc "$@" -o "$work/check"
python3 tests/archives.py "$work"
TMPDIR="$work/" "$work/check" "$work"
if [ -x ../target/release/ferry ]; then
  ../target/release/ferry look "$work/Shelf" --data "$work/Index" --json > "$work/look.json"
  ../target/release/ferry shelf "$work/Shelf" --data "$work/Index" --json > "$work/shelf.json"
  python3 - "$work/shelf.json" <<'PYTHON'
import json, sys
with open(sys.argv[1]) as file:
    works = json.load(file)["works"]
assert sorted(w["title"] for w in works) == ["Day", "Dusk", "Night", "Night 2"], works
assert all(w["pages"] == 2 and w["opens"] for w in works)
print("Ferry opened all four imported comics with two pages each.")
PYTHON
fi
for sdk in iphoneos iphonesimulator; do
  target=arm64-apple-ios17.0
  if [ "$sdk" = iphonesimulator ]; then target=$target-simulator; fi
  xcrun --sdk "$sdk" swiftc -sdk "$(xcrun --sdk "$sdk" --show-sdk-path)" -target "$target" "$@" -o "$work/$sdk"
  otool -L "$work/$sdk" | grep /usr/lib/libarchive
done
