#!/bin/sh
# Exact's headless test host has no AppKit toolbar. Exercise the Mac layout
# in a disposable copy, without changing any production defaults.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R assets look screens app.forma app.json app.ts "$work/"
tar --exclude=Frameworks -cf - modules | tar -xf - -C "$work"
sed 's/derive mac = device.platform == "macos"/derive mac = true/' app.contract > "$work/app.contract"
sed '/^test "/,$d' app.test.contract > "$work/app.test.contract"
cat >> "$work/app.test.contract" <<'TEST'
test "empty views keep the same toolbar and actions on a Mac":
  size 1120x760
  answer call "shelf" with {"series":[],"next":null}
  answer call "reading" with []
  answer call "piles" with []
  answer call "tally" with {"fresh":0,"reading":0,"read":0,"lacking":0}
  clock data
  tap "aboard"
  clock +1000
  tap "first-look"
  clock settle
  tap "rail-open"
  clock data
  expect tree has "docked"
  expect tree has "search"
  expect tree has "first-add"
  tap "view-new"
  expect tree has "first-add"
  expect tree has "search"
  tap "view-read"
  clock data
  clock settle
  expect state show == "read"
  expect tree has "first-add"
  expect tree missing "nothing"
  expect tree has "search"
  tap "view-all"
  clock data
  clock settle
  expect tree has "first-add"
  expect tree has "search"
  expect tree has "docked"

test "a populated shelf keeps covers during sort and a zero-match view stays distinct":
  size 1040x700
  clock data
  tap "rail-open"
  clock data
  tap "sort-added"
  expect tree has "series-2"
  clock data
  clock settle
  expect tree has "series-2"
  answer call "shelf" with {"series":[],"next":null}
  tap "view-read"
  expect tree has "series-2"
  clock data
  clock settle
  expect tree has "nothing"
  expect tree missing "first"
  expect tree has "search"
TEST
cd "$work"
"${EXACT:?Set EXACT to the Exact checkout}/target/release/exact" test
