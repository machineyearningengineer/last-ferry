#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
swiftc -swift-version 6 modules/ferry/apple/Ours.swift modules/ferry/macos/Drop.swift tests/CheckKeys.swift -o "$work/check"
"$work/check"
swiftc -swift-version 6 -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Tint.swift modules/ferry/apple/Prints.swift modules/ferry/apple/Lost.swift modules/ferry/apple/Ours.swift tests/CheckPrints.swift -o "$work/prints"
"$work/prints"
swiftc -swift-version 6 -parse-as-library modules/ferry/apple/Ours.swift modules/ferry/apple/Lost.swift tests/CheckLost.swift -o "$work/lost"
"$work/lost"
swiftc -swift-version 6 -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Tint.swift modules/ferry/apple/Prints.swift modules/ferry/apple/Lost.swift modules/ferry/apple/Ours.swift modules/ferry/apple/Ways.swift tests/CheckWays.swift -o "$work/ways"
"$work/ways"
swiftc -swift-version 6 -D STREAM_TEST modules/ferry/apple/Tiles.swift modules/ferry/apple/Lost.swift modules/ferry/apple/Ours.swift modules/ferry/apple/StreamPages.swift tests/CheckTiles.swift -o "$work/tiles"
"$work/tiles"
swiftc -swift-version 6 -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Leaf.swift modules/ferry/apple/PageWords.swift modules/ferry/apple/PageMarks.swift modules/ferry/apple/Shapes.swift modules/ferry/apple/Tint.swift modules/ferry/apple/Prints.swift modules/ferry/apple/Lost.swift modules/ferry/apple/Trim.swift \
  modules/ferry/apple/Stage.swift modules/ferry/apple/Keys.swift modules/ferry/macos/Chord.swift modules/ferry/apple/Ours.swift modules/ferry/macos/Book.swift modules/ferry/macos/LeafView.swift tests/CheckReader.swift -o "$work/reader"
"$work/reader"
swiftc -swift-version 6 -parse-as-library modules/ferry/apple/Ours.swift modules/ferry/macos/Feel.swift tests/CheckFeel.swift -o "$work/feel"
"$work/feel"
swiftc -swift-version 6 modules/ferry/apple/Pace.swift modules/ferry/apple/Bubbles.swift tests/CheckPace.swift -o "$work/pace"
"$work/pace"

swiftc -swift-version 6 -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Tint.swift modules/ferry/apple/Prints.swift modules/ferry/apple/Lost.swift modules/ferry/apple/Ours.swift modules/ferry/apple/Ways.swift modules/ferry/apple/Helm.swift modules/ferry/macos/HelmView.swift tests/CheckHelm.swift -o "$work/helm"
"$work/helm"
<<<<<<< HEAD
swiftc -swift-version 6 -parse-as-library -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Leaf.swift modules/ferry/apple/PageWords.swift modules/ferry/apple/PageMarks.swift modules/ferry/apple/Shapes.swift modules/ferry/apple/Trim.swift modules/ferry/apple/Tint.swift modules/ferry/apple/Prints.swift modules/ferry/apple/Ours.swift modules/ferry/apple/Helm.swift modules/ferry/apple/Peek.swift tests/CheckPeek.swift -o "$work/peek"
||||||| parent of f0e6c7c5 (Say when a picture is missing, and ask for it again)
swiftc -swift-version 6 -parse-as-library -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Leaf.swift modules/ferry/apple/PageWords.swift modules/ferry/apple/PageMarks.swift modules/ferry/apple/Shapes.swift modules/ferry/apple/Trim.swift modules/ferry/apple/Tint.swift modules/ferry/apple/Prints.swift modules/ferry/apple/Ours.swift modules/ferry/apple/Peek.swift tests/CheckPeek.swift -o "$work/peek"
=======
swiftc -swift-version 6 -parse-as-library -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Leaf.swift modules/ferry/apple/PageWords.swift modules/ferry/apple/PageMarks.swift modules/ferry/apple/Shapes.swift modules/ferry/apple/Trim.swift modules/ferry/apple/Tint.swift modules/ferry/apple/Prints.swift modules/ferry/apple/Lost.swift modules/ferry/apple/Ours.swift modules/ferry/apple/Peek.swift tests/CheckPeek.swift -o "$work/peek"
>>>>>>> f0e6c7c5 (Say when a picture is missing, and ask for it again)
"$work/peek"
swiftc -swift-version 6 -parse-as-library modules/ferry/macos/TopBar.swift tests/CheckBar.swift -o "$work/bar"
"$work/bar"
swiftc -swift-version 6 -parse-as-library modules/ferry/apple/Ours.swift modules/ferry/macos/Hug.swift tests/CheckHug.swift -o "$work/hug"
swiftc -swift-version 6 -parse-as-library modules/ferry/macos/Haul.swift tests/CheckHaul.swift -o "$work/haul"
"$work/haul"
swiftc -swift-version 6 -parse-as-library -D STREAM_TEST modules/ferry/apple/StreamPages.swift modules/ferry/apple/Tint.swift modules/ferry/apple/Prints.swift modules/ferry/apple/Lost.swift modules/ferry/apple/Ours.swift modules/ferry/apple/Ways.swift modules/ferry/apple/Helm.swift modules/ferry/apple/Shore.swift modules/ferry/macos/ShoreView.swift tests/CheckShore.swift -o "$work/shore"
"$work/shore"
"$work/hug"
