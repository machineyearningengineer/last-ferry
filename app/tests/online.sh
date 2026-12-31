#!/bin/sh
# Your places in what you read online, and the header that follows the page.
set -eu
cd "$(dirname "$0")/.."
umask 077
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# The app's own modules aren't here, so the check stands in for the few things these ask of them.
sed '/^import ExactAppModules$/d' modules/ferry/apple/Fold.swift > "$work/Fold.swift"
swiftc -swift-version 6 -D STREAM_TEST -parse-as-library modules/ferry/apple/OnlinePlaces.swift "$work/Fold.swift" tests/CheckOnline.swift -o "$work/check"
HOME="$work" TMPDIR="$work" "$work/check" "$work"
