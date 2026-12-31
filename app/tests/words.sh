#!/bin/sh
# The words of a PDF stay with its pages, and a highlight stays on its words.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
. tests/door.sh
from=modules/ferry/apple
# The one line of the reader that the writing desk needs.
printf 'import AppKit\nclass Sheet: NSView { override var isFlipped: Bool { true } }\n' > "$work/Sheet.swift"
swiftc -swift-version 6 -parse-as-library -F "$work" $from/ArchiveComic.swift $from/PDFComic.swift $from/PageWords.swift $from/PageMarks.swift $from/Desk.swift $from/Ours.swift modules/ferry/macos/DeskStage.swift "$work/Sheet.swift" tests/CheckWords.swift -o "$work/check"
TMPDIR="$work/" "$work/check" "$@"
