#!/bin/sh
# Give the headless host a way to redeliver a finished call. Run the real
# completion handlers with a simulated wake counter, without adding controls to the app.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R assets look screens app.forma app.json app.ts "$work/"
tar --exclude=Frameworks -cf - modules | tar -xf - -C "$work"
sed 's/^  resource wakes = woke() as shape number else empty()$/  state wakes = 0/
 /^  action showLocalPage:/i\
  action replayCompletion:\
    wakes = wakes + 1\
    if checking_screen != "":\
      showLocalPage()\
    else:\
      openLinked()
/testId="reader"):$/a\
            button("Deliver again", press=replayCompletion, testId="replay")
' app.contract > "$work/app.contract"
sed '/^test "/,$d' app.test.contract > "$work/app.test.contract"
cat >> "$work/app.test.contract" <<'TEST'
test "two repeated deliveries keep a single local page open":
  size 375x667
  clock data
  answer call "localPage" with {"caption":"River · Chapter 1","release":"r2","page":3,"available":true,"revision":1,"alternative":null}
  tap "other"
  tap "marks"
  clock settle
  clock data
  tap "reopen-page"
  clock data
  clock settle
  clock data
  expect state opening == 1
  expect state jumps == 1
  tap "replay"
  clock data
  expect state wakes == 1
  tap "replay"
  clock settle
  clock data
  expect state wakes == 2
  expect state opening == 1
  expect state jumps == 1
  expect state release == "r2"
  expect state on == 3
  expect state previewing_link == true
  expect state saving_for == ""
  back
  clock settle
  clock data
  expect state release == ""
  expect tree has "other"
test "a redelivered handoff previews once and leaves the shelf one step away":
  size 390x844
  clock data
  tap "new"
  tap "copy"
  clock settle
  type "link" "ferry:key/release?page=print"
  answer call "openComic" with {"release":"r2","page":4}
  tap "copy-go"
  clock data
  clock settle
  clock data
  expect state opening == 1
  expect state jumps == 1
  expect state on == 4
  tap "replay"
  clock data
  expect state wakes == 1
  tap "replay"
  clock settle
  clock data
  expect state wakes == 2
  expect state opening == 1
  expect state jumps == 1
  expect state release == "r2"
  expect state on == 4
  expect state previewing_link == true
  expect state saving_for == ""
  back
  clock settle
  clock data
  expect state release == ""
  expect tree has "other"
TEST
cd "$work"
"${EXACT:?Set EXACT to the Exact checkout}/target/release/exact" test
