#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
umask 077
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir "$dir/Books" "$dir/Talk" "$dir/Other"
# Exercise production folder checks and the local macOS engine without the system file picker.
(echo 'import Darwin'; echo 'import Foundation'; echo 'import FerryDoor'; sed -n '/^actor LocalDiscussions/,$p' app/modules/ferry/apple/Discussion.swift) > "$dir/Local.swift"
swiftc -swift-version 6 -F app/modules/ferry/macos/Frameworks/macosx -framework FerryDoor -framework Security -framework SystemConfiguration -framework CoreFoundation "$dir/Local.swift" app/tests/discussion-native.swift -o "$dir/Test"
HOME="$dir" TMPDIR="$dir" "$dir/Test" "$dir"
