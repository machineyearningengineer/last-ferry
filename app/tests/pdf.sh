#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
swiftc -swift-version 6 modules/ferry/apple/PDFComic.swift tests/CheckPDF.swift -o "$work/check"
TMPDIR="$work/" "$work/check"
