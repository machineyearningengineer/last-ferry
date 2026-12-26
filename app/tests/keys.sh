#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
swiftc -swift-version 6 modules/ferry/macos/SearchKey.swift modules/ferry/macos/Drop.swift tests/CheckKeys.swift -o "$work/check"
"$work/check"
swiftc -swift-version 6 modules/ferry/apple/Prints.swift tests/CheckPrints.swift -o "$work/prints"
"$work/prints"
swiftc -swift-version 6 modules/ferry/apple/Tiles.swift tests/CheckTiles.swift -o "$work/tiles"
"$work/tiles"
