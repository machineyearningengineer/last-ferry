#!/bin/sh
# Exact's headless test host has no AppKit toolbar. Exercise the Mac layout
# in a disposable copy, without changing any production defaults.
set -eu
cd "$(dirname "$0")/.."
# Check real toolbar bindings before forcing the desktop layout. Headless
# interaction tests alone cannot catch a menu without a native anchor.
exact="${EXACT:?Set EXACT to the Exact checkout}/target/release/exact"
"$exact" check ios
"$exact" check macos
sh tests/replay.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R assets look screens app.forma app.json app.ts "$work/"
tar --exclude=Frameworks -cf - modules | tar -xf - -C "$work"
# Size alone does not select the touch controls on a Mac test host.
sed 's/derive mac = device.platform == "macos"/derive mac = false/' app.contract > "$work/app.contract"
sed '/^test "/,$d' app.test.contract > "$work/app.test.contract"
cat >> "$work/app.test.contract" <<'TEST'
test "touch commands keep full targets even when the menu scrolls":
  size 320x480
  clock data
  tap "new"
  expect layout "add" height == 48
  expect layout "shelf-menu" left >= 16
  tap "other"
  expect layout "marks" height == 48
  expect layout "shelf-menu" right <= 304
  expect layout "shelf-menu" bottom <= 464
  tap "privacy-open"
  clock settle
  expect tree missing "shelf-menu"
  expect tree has "privacy-feedback"
TEST
(cd "$work" && "$exact" test)
sed 's/derive mac = device.platform == "macos"/derive mac = true/' app.contract > "$work/app.contract"
sed '/^test "/,$d' app.test.contract > "$work/app.test.contract"
cat >> "$work/app.test.contract" <<'TEST'
test "a missing page on a Mac stays in Bookmarks until you close it":
  size 1120x760
  clock data
  answer call "localPage" with {"caption":"River · Chapter 1","release":"r2","page":3,"available":true,"revision":1,"alternative":null}
  tap "other"
  clock data
  tap "marks"
  clock settle
  clock data
  answer call "localPage" with {"caption":"River · Chapter 1","release":"r2","page":3,"available":false,"revision":1,"alternative":null}
  tap "reopen-page"
  clock data
  clock settle
  expect tree has "page-missing"
  expect tree has "reopen-title"
  expect tree missing "reopen-page"
  expect state release == ""
  tap "close"
  clock settle
  clock data
  expect state release == ""
  expect tree has "other"
  expect tree missing "reopen-page"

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

  tap "rail-open"
  clock +60
  tap "rail-open"
  clock settle
  expect tree has "docked"
  tap "rail-open"
  clock settle
  expect tree missing "docked"
  tap "arriving"
  clock settle
  expect tree has "all-here"
  tap "close"
  clock settle
  tap "new"
  clock data
  expect tree has "shelf-menu"
  expect tree has "add"
  tap "other"
  clock data
  expect tree has "settings-open"
  expect tree missing "batch-open"
  expect tree has "removed-open"
  expect tree missing "add"
  tap "dismiss-menu"
  expect tree missing "shelf-menu"
  tap "new"
  clock data
  tap "servers-open"
  expect tree missing "shelf-menu"
  clock settle
  clock data
  expect tree has "servers-say"
  tap "close"
  clock settle
  tap "other"
  clock data
  tap "devices-open"
  clock settle
  expect tree has "pair-code"

test "Privacy reaches shelf permissions and feedback from the Mac menu":
  size 960x640
  clock data
  tap "other"
  clock data
  tap "privacy-open"
  clock settle
  expect tree missing "shelf-menu"
  expect text "privacy-reports" == "Ferry sends no usage or error reports"
  tap "privacy-audience"
  clock settle
  clock data
  tap "seen-choose"
  expect tree has "seen-who"
  back
  clock settle
  tap "privacy-feedback"
  clock settle
  expect disabled "feedback-review"
  expect tree missing "feedback-save"

test "Mac More opens Feedback and discarding clears the text":
  size 1120x760
  clock data
  tap "other"
  clock data
  expect tree has "shelf-menu"
  tap "feedback-open"
  clock settle
  expect tree missing "shelf-menu"
  expect disabled "feedback-review"
  type "feedback-observed" "The focus moved"
  expect enabled "feedback-review"
  answer call "feedbackDraft" with "Reviewed draft"
  tap "feedback-review"
  clock data
  tap "feedback-discard"
  clock settle
  expect state draft_observed == ""
  tap "other"
  clock data
  tap "feedback-open"
  clock settle
  expect disabled "feedback-review"

test "shelf commands follow the toolbar group":
  size 1120x760
  clock data
  tap "other"
  clock data
  expect layout "shelf-menu" right == 764
  expect layout "shelf-menu" height <= 392
  expect layout "marks" height == 36
  expect tree has "batch-open"
  expect tree missing "add-another"
  tap "new"
  clock data
  expect layout "shelf-menu" right == 728
  expect tree has "add-another"
  expect tree missing "marks"

test "search dismisses a menu in a small window":
  size 480x360
  answer call "find" with {"series":[],"guess":false}
  clock data
  tap "new"
  clock data
  expect layout "shelf-menu" left >= 16
  expect layout "shelf-menu" bottom <= 344
  type "search" "blue"
  expect tree missing "shelf-menu"

test "a narrow shelf slides the list over the covers":
  size 800x700
  clock data
  tap "rail-open"
  clock settle
  expect tree has "peeking"
  tap "peek-away"
  clock settle
  expect tree missing "peeking"

test "More replaces the temporary drawer and a second tap dismisses it":
  size 800x700
  answer call "toolbarInset" with 44
  clock data
  tap "rail-open"
  clock settle
  expect tree has "peeking"
  tap "other"
  clock data
  clock settle
  expect tree missing "peeking"
  expect layout "shelf-menu" right == 740
  tap "other"
  expect tree missing "shelf-menu"

test "the right inspector can close without losing the left rail":
  size 1240x740
  clock data
  tap "rail-open"
  clock settle
  tap "series-1" contextmenu
  tap "about-it"
  clock settle
  expect tree has "details-rail"
  expect tree has "docked"
  tap "close"
  clock settle
  expect tree missing "details-rail"
  expect tree has "docked"
  expect tree has "series-1"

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
"$exact" test
