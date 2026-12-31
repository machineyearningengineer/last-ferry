#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
swiftc -swift-version 6 modules/ferry/apple/Ours.swift modules/ferry/macos/SearchKey.swift modules/ferry/macos/Drop.swift tests/CheckKeys.swift -o "$work/check"
"$work/check"
swiftc -swift-version 6 modules/ferry/apple/Prints.swift modules/ferry/apple/Ours.swift tests/CheckPrints.swift -o "$work/prints"
"$work/prints"
swiftc -swift-version 6 modules/ferry/apple/Prints.swift modules/ferry/apple/Ours.swift modules/ferry/apple/Ways.swift tests/CheckWays.swift -o "$work/ways"
"$work/ways"
swiftc -swift-version 6 -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Tiles.swift tests/CheckTiles.swift -o "$work/tiles"
"$work/tiles"
swiftc -swift-version 6 -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Leaf.swift modules/ferry/apple/Prints.swift modules/ferry/apple/Trim.swift \
  modules/ferry/apple/Stage.swift modules/ferry/apple/Ours.swift modules/ferry/macos/Book.swift modules/ferry/macos/LeafView.swift tests/CheckReader.swift -o "$work/reader"
"$work/reader"
swiftc -swift-version 6 -parse-as-library modules/ferry/apple/Ours.swift modules/ferry/macos/Feel.swift tests/CheckFeel.swift -o "$work/feel"
"$work/feel"
