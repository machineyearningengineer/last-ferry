#!/bin/sh
# Run the same export code as the system pickers against a private folder.
set -eu
cd "$(dirname "$0")/../.."
umask 077
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
swiftc -swift-version 6 app/modules/ferry/apple/FeedbackFile.swift app/tests/feedback-file.swift -o "$work/test"
TMPDIR="$work" "$work/test" "$work"
