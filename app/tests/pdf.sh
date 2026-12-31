#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
. tests/door.sh
swiftc -swift-version 6 -F "$work" modules/ferry/apple/ArchiveComic.swift modules/ferry/apple/PDFComic.swift modules/ferry/apple/PageWords.swift tests/CheckPDF.swift -o "$work/check"
TMPDIR="$work/" "$work/check"
