#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
. tests/door.sh
set -- -swift-version 6 -F "$work" modules/ferry/apple/ArchiveComic.swift modules/ferry/apple/PDFComic.swift tests/CheckArchive.swift
swiftc "$@" -o "$work/check"
python3 tests/archives.py "$work"
TMPDIR="$work/" "$work/check" "$work"
for sdk in iphoneos iphonesimulator; do
  target=arm64-apple-ios17.0
  if [ "$sdk" = iphonesimulator ]; then target=$target-simulator; fi
  xcrun --sdk "$sdk" swiftc -sdk "$(xcrun --sdk "$sdk" --show-sdk-path)" -target "$target" "$@" -o "$work/$sdk"
  otool -L "$work/$sdk" | grep /usr/lib/libarchive
done
