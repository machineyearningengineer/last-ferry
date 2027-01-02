#!/bin/sh
# Exercise the Mac layout and the touch layout in a disposable copy, without
# changing any production defaults.
set -eu
cd "$(dirname "$0")/.."
# Headless interaction tests alone can't catch what each platform refuses.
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

test "the longest touch menu stays on a small screen":
  size 320x480
  clock data
  tap "other"
  expect layout "marks" height == 48
  expect layout "shelf-menu" right <= 308
  expect layout "shelf-menu" bottom <= 464
  tap "privacy-open"
  clock settle
  expect tree missing "shelf-menu"
  expect tree has "privacy-reports"

test "a chapter's details are a sheet on a phone, and it goes once you've caught up":
  size 393x852
  clock data
  tap "series-1"
  clock settle
  clock data
  tap "work-r5" contextmenu
  clock settle
  expect tree has "editions-sheet"
  expect tree missing "chapter-rail"
  tap "up-to-here"
  clock settle
  clock data
  expect tree missing "editions"
  expect state undo_says == "Marked 3 chapters as read"

test "on a phone a place's menu is a stage of the same sheet, and putting one away leaves Undo in reach":
  size 402x760
  clock data
  tap "rail-open"
  clock settle
  clock data
  tap "view-reading" contextmenu
  clock settle
  expect state showing == "place"
  expect tree missing "place-beside"
  tap "place-hide"
  clock settle
  clock data
  expect state sheeted == false
  expect tree has "undo-now"
  tap "undo-now"
  clock settle
  expect state hidden_parts == []
TEST
(cd "$work" && "$exact" test --target macos)
sed 's/derive mac = device.platform == "macos"/derive mac = true/' app.contract > "$work/app.contract"
sed '/^test "/,$d' app.test.contract > "$work/app.test.contract"
cat >> "$work/app.test.contract" <<'TEST'
test "a missing page on a Mac stays in Starred until you close it":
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

test "a series on a Mac shows once it's ready, and stays while it's asked for again":
  size 1120x760
  clock data
  tap "series-1"
  clock data
  expect state whole_page == true
  clock +10
  expect state met == "1"
  tap "rate-no"
  clock data
  expect state whole_page == true
  clock +250
  expect state whole_page == true

test "a series on a Mac that never says what it is still shows":
  size 1120x760
  answer call "about" with {"is":null,"maybe":null,"sources":null,"id":"","title":"Blue Hour","here":10,"chapters":10,"missing":2,"read":1,"cover":"aa","first":"r1","sending":false,"now":{"title":"Chapter 2","label":"Chapter 2","name":"","date":"","maker":"Moth","lang":"English","revision":1,"volume":null,"number":"2","release":"r2","page":5,"pages":8,"done":false,"away":"","newer":null,"fixed":null,"note":null,"changed":null},"usual":"Moth, in English","blurb":"A lamplighter walks the harbour.","also":["L’Heure bleue"],"people":["Ann"],"tags":["Harbour"],"makers":["Moth","Zed"],"maker":null,"way":null,"rating":null,"private":false,"with":[]}
  clock data
  tap "series-1"
  clock data
  expect state whole_page == false
  clock +250
  expect state whole_page == true

test "empty views keep the same toolbar and actions on a Mac":
  size 1120x760
  answer call "shelf" with {"series":[],"next":null}
  answer call "reading" with []
  answer call "piles" with []
  answer call "tally" with {"fresh":0,"reading":0,"read":0,"lacking":0,"updated":0,"other":0,"nocopy":0}
  clock data
  tap "aboard"
  clock +1000
  tap "first-look"
  clock +250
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
  tap "dismiss-menu"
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

test "Privacy opens from the Mac menu":
  size 960x640
  clock data
  tap "other"
  clock data
  tap "privacy-open"
  clock settle
  expect tree missing "shelf-menu"
  expect text "privacy-reports" == "Ferry sends no usage or error reports"
  expect tree has "privacy-reading"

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

test "shelf commands hang from their own buttons":
  size 1120x760
  clock data
  tap "other"
  clock data
  expect layout "shelf-menu" left == layout "other" left within 0.5
  expect layout "shelf-menu" bottom <= 744
  expect layout "marks" height == 36
  expect tree has "batch-open"
  expect tree missing "add-another"
  tap "dismiss-menu"
  tap "new"
  clock data
  expect layout "shelf-menu" left == layout "new" left within 0.5
  expect tree has "add-another"
  expect tree missing "marks"

test "a click away closes a menu in a small window":
  size 480x360
  answer call "find" with {"series":[],"guess":false}
  clock data
  tap "new"
  clock data
  expect layout "shelf-menu" left >= 16
  expect layout "shelf-menu" bottom <= 344
  tap "dismiss-menu"
  expect tree missing "shelf-menu"
  tap "search-open"

test "a narrow shelf slides the list over the covers":
  size 800x700
  clock data
  tap "rail-open"
  clock settle
  expect tree has "peeking"
  tap "peek-away"
  clock settle
  expect tree missing "peeking"

test "More replaces the temporary drawer and a click away only closes it":
  size 800x700
  clock data
  tap "rail-open"
  clock settle
  expect tree has "peeking"
  tap "other"
  clock data
  clock settle
  expect tree missing "peeking"
  expect layout "shelf-menu" left == layout "other" left within 0.5
  tap "dismiss-menu"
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

test "a chapter's details open beside its list, and its page stays put":
  size 1240x740
  clock data
  tap "series-1"
  clock settle
  clock data
  tap "others-r2"
  clock data
  clock settle
  expect tree has "chapter-rail"
  expect tree missing "editions-sheet"
  expect state side_chapter == "r2"
  expect layout "chapters" right <= 876
  tap "work-r5" contextmenu
  clock data
  clock settle
  expect state side_chapter == "r5"
  expect tree has "chapter-rail"
  tap "up-to-here"
  clock data
  clock settle
  expect tree has "chapter-rail"
  expect state undo_says == "Marked 3 chapters as read"
  tap "edition-discuss"
  clock settle
  expect tree has "discussion-sheet"
  expect tree has "chapter-rail"
  back
  clock settle
  expect tree missing "discussion-sheet"
  expect tree has "chapter-rail"
  tap "close"
  clock settle
  expect tree missing "chapter-rail"
  expect tree has "chapters"
  tap "others-r2"
  clock settle
  expect tree has "chapter-rail"
  tap "others-r2"
  clock settle
  expect tree missing "chapter-rail"

test "removing one chapter from the rail leaves you on its series":
  size 1240x740
  clock data
  tap "series-1"
  clock settle
  clock data
  tap "others-r2"
  clock data
  clock settle
  answer call "removeEverywhere" with {"id":"g1","removed":1,"title":"Chapter 2"}
  tap "remove-everywhere"
  clock data
  clock settle
  expect tree missing "chapter-rail"
  expect tree has "chapters"
  expect state undoable == "g1"

test "a small window lays a chapter's details over the list":
  size 800x700
  clock data
  tap "series-1"
  clock settle
  clock data
  tap "others-r2"
  clock data
  clock settle
  expect tree has "chapter-rail"
  expect state chapter_room == 0
  expect layout "chapters" right == 800
  tap "close"
  clock settle
  expect tree missing "chapter-rail"

test "a chapter's details in Contents stay in the drawer":
  size 1240x740
  clock data
  tap "series-1"
  clock settle
  clock data
  tap "work-r2"
  clock settle
  clock data
  tap "contents"
  clock settle
  clock data
  tap "others-r2"
  clock settle
  expect tree has "drawer-further"
  expect tree missing "chapter-rail"
TEST
cd "$work"
"$exact" test --target macos
