#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
umask 077
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
swiftc -swift-version 6 -D STREAM_TEST modules/ferry/apple/StreamPages.swift tests/CheckStream.swift -o "$work/check"
HOME="$work" TMPDIR="$work" "$work/check" "$work"
swiftc -swift-version 6 -D STREAM_TEST modules/ferry/apple/OnlinePlaces.swift tests/CheckPlaces.swift -o "$work/places"
"$work/places" "$work"
swiftc -swift-version 6 -D STREAM_TEST -parse-as-library modules/ferry/apple/StreamPages.swift modules/ferry/apple/Patience.swift tests/CheckPatience.swift -o "$work/patience"
"$work/patience"
