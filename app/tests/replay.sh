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
  action simulateWake:\
    wakes = wakes + 1\
  state interruption = ""\
  action interruptNext(kind: string):\
    interruption = kind\
  action afterSend:\
    if interruption == "wake":\
      simulateWake()\
    elif interruption == "pair":\
      typePair("ferry://test.invalid/?pair=ab#two")\
    elif interruption == "address":\
      setAddress("https://other.example")\
    interruption = ""\
  action replayCompletion:\
    simulateWake()\
    if checking_screen != "":\
      showLocalPage()\
    else:\
      openLinked()
/testId="reader"):$/a\
            button("Deliver again", press=replayCompletion, testId="replay")
' app.contract | sed -E '/^                elif showing == "(devices|servers|removed|copy|discussion)":$/ {
  a\
                  button("Wake", press=simulateWake, testId="wake")\
                  button("Wake before reply", press=interruptNext("wake"), testId="interrupt")\
                  button("Change pair link", press=interruptNext("pair"), testId="change-pair")\
                  button("Change address", press=interruptNext("address"), testId="change-address")
}' > "$work/app.contract"
# Exact normally delivers a fixture answer before the next tap. For a late
# reply, run the interruption in the sending action, before its callback.
# Log calls before the headless host answers. Record the actual last
# argument for pairing, chapter lookup and sharing to distinguish a
# preview from an approval. These fixtures contain synthetic data only.
for file in app.contract screens/servers.contract screens/discussion.contract; do
  awk '
    /^  state wakes = 0$/ { print "  state commands = \"\"" }
    /^ +send [a-z_]+ = [a-zA-Z]+\(/ {
      fn = $4
      sub(/\(.*/, "", fn)
      if (fn ~ /^(join|openComic|serverSharing)$/) {
        arg = $0
        sub(/^.*, /, "", arg)
        sub(/\)$/, "", arg)
        label = fn "(${" arg "})"
      } else {
        label = fn
      }
      # One tap can send two of these, and nothing here is about them.
      if (fn == "forget" || fn == "put") { print; next }
      match($0, /^ +/)
      print substr($0, 1, RLENGTH) "commands = `${commands}/" label "`"
      print
      if (fn ~ /^(join|openComic|serverSharing|writeTalk|disconnect|emptyBin|connect|destination)$/)
        print substr($0, 1, RLENGTH) "afterSend()"
      next
    }
    { print }
  ' "$work/$file" > "$work/traced"
  mv "$work/traced" "$work/$file"
done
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
  expect state commands == "/localPage"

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
  expect state commands == "/openComic(false)"

test "waking disarms permanent deletion even when the refreshed bin looks the same":
  size 390x844
  answer call "removed" with [{"id":"77","title":"Blue Hour","chapters":10,"days":26,"here":10,"size":"12 MB"}]
  clock data
  tap "other"
  tap "removed-open"
  clock settle
  clock data
  tap "empty"
  expect name "empty" == "Yes, delete them for good"
  tap "wake"
  clock data
  tap "wake"
  clock data
  expect name "empty" == "Delete them now"
  tap "empty"
  expect name "empty" == "Yes, delete them for good"
  expect state emptied_screen == ""
  expect state commands == ""
  answer call "emptyBin" with true
  tap "interrupt"
  tap "empty"
  expect state interruption == ""
  tap "wake"
  clock data
  expect state commands == "/emptyBin"

test "waking keeps a pairing link but forgets consent to leave the current group":
  size 390x844
  answer call "join" with {"with":null,"heard":0,"others":["Desk"]}
  clock data
  tap "other"
  tap "devices-open"
  clock settle
  tap "devices-more"
  type "pair-link" "ferry://test.invalid/?pair=ab#one"
  tap "pair-go"
  clock data
  expect tree has "pair-leaving"
  tap "wake"
  clock data
  tap "wake"
  clock data
  expect state pairing == "ferry://test.invalid/?pair=ab#one"
  expect name "pair-go" == "Pair"
  expect tree missing "pair-leaving"
  tap "pair-go"
  clock data
  expect tree has "pair-leaving"
  expect state commands == "/join(false)/join(false)"
  answer call "join" with {"with":"Desk","heard":0,"others":[]}
  tap "interrupt"
  tap "pair-go"
  expect state interruption == ""
  tap "wake"
  clock data
  expect state commands == "/join(false)/join(false)/join(true)"

test "waking requires another local lookup before offering a download":
  size 390x844
  clock data
  tap "new"
  tap "copy"
  clock settle
  type "link" "ferry:key/release"
  fail call "openComic" as unavailable times 1
  tap "copy-go"
  clock data
  expect name "copy-go" == "Copy and open"
  tap "wake"
  clock data
  tap "wake"
  clock data
  expect name "copy-go" == "Open"
  expect state link == "ferry:key/release"
  fail call "openComic" as unavailable times 1
  tap "copy-go"
  clock data
  expect state trying_copy == false
  expect name "copy-go" == "Copy and open"
  expect state commands == "/openComic(false)/openComic(false)"
  fail call "openComic" as unavailable times 1
  tap "interrupt"
  tap "copy-go"
  expect state interruption == ""
  tap "wake"
  clock data
  expect state commands == "/openComic(false)/openComic(false)/openComic(true)"

test "forgetting a server after a wake needs two fresh taps":
  size 390x844
  answer call "servers" with [{"at":"s1","title":"Attic"}]
  clock data
  tap "new"
  tap "servers-open"
  clock settle
  clock data
  tap "forget-s1"
  expect tree has "forget-says"
  tap "wake"
  clock data
  tap "wake"
  clock data
  expect name "forget-s1" == "Forget Attic"
  tap "forget-s1"
  expect tree has "forget-says"
  expect state disconnecting == ""
  expect state commands == ""
  tap "interrupt"
  tap "forget-s1"
  expect state interruption == ""
  tap "wake"
  clock data
  expect state commands == "/disconnect"

test "a sharing preview cannot grant access after waking":
  size 390x844
  answer call "servers" with [{"at":"s1","title":"Attic"}]
  answer call "serverSharing" with {"server":"Attic","public":true,"series":[{"id":"a","title":"Crossing","private":true}],"confirm":"","applied":false}
  clock data
  tap "new"
  tap "servers-open"
  clock settle
  clock data
  tap "sharing-s1"
  clock data
  answer call "serverSharing" with {"server":"Attic","public":true,"series":[{"id":"a","title":"Crossing","private":true}],"confirm":"share-checked","applied":false}
  tap "access-share"
  clock data
  expect tree has "access-apply"
  tap "wake"
  clock data
  tap "wake"
  clock data
  expect tree missing "access-apply"
  expect tree has "access-share"
  answer call "serverSharing" with {"server":"Attic","public":true,"series":[{"id":"a","title":"Crossing","private":true}],"confirm":"fresh","applied":false}
  tap "access-share"
  clock data
  expect tree has "access-apply"
  expect state commands == "/serverSharing()/serverSharing()/serverSharing()"
  answer call "serverSharing" with {"server":"Attic","public":true,"series":[],"confirm":"","applied":true}
  tap "interrupt"
  tap "access-apply"
  expect state interruption == ""
  tap "wake"
  clock data
  expect state commands == "/serverSharing()/serverSharing()/serverSharing()/serverSharing(fresh)"

test "a pairing warning delivered after waking cannot replace a group":
  size 390x844
  answer call "join" with {"with":null,"heard":0,"others":["Desk"]}
  clock data
  tap "other"
  tap "devices-open"
  clock settle
  tap "devices-more"
  type "pair-link" "ferry://test.invalid/?pair=ab#one"
  tap "interrupt"
  tap "pair-go"
  expect state wakes == 1
  clock data
  expect tree missing "pair-leaving"
  tap "wake"
  clock data
  expect tree missing "pair-leaving"
  expect name "pair-go" == "Pair"
  tap "pair-go"
  clock data
  expect tree has "pair-leaving"
  expect state commands == "/join(false)/join(false)"

test "editing a pairing link while the previous check is in flight cancels the warning":
  size 390x844
  answer call "join" with {"with":null,"heard":0,"others":["Desk"]}
  clock data
  tap "other"
  tap "devices-open"
  clock settle
  tap "devices-more"
  type "pair-link" "ferry://test.invalid/?pair=ab#one"
  tap "change-pair"
  tap "pair-go"
  clock data
  expect state pairing == "ferry://test.invalid/?pair=ab#two"
  expect tree missing "pair-leaving"
  expect state commands == "/join(false)"

test "a late sharing preview leaves the server private until reviewed again":
  size 390x844
  answer call "servers" with [{"at":"s1","title":"Attic"}]
  answer call "serverSharing" with {"server":"Attic","public":false,"series":[{"id":"a","title":"Crossing","private":true}],"confirm":"","applied":false}
  clock data
  tap "new"
  tap "servers-open"
  clock settle
  clock data
  tap "sharing-s1"
  clock data
  answer call "serverSharing" with {"server":"Attic","public":false,"series":[{"id":"a","title":"Crossing","private":true}],"confirm":"old","applied":false}
  tap "interrupt"
  tap "access-share"
  expect state wakes == 1
  clock data
  expect tree missing "access-apply"
  tap "wake"
  clock data
  expect tree missing "access-apply"
  expect tree has "access-share"
  expect text "access-state-a" == "Private"
  expect state commands == "/serverSharing()/serverSharing()"

test "a late missing chapter answer cannot enable downloads":
  size 390x844
  clock data
  tap "new"
  tap "copy"
  clock settle
  type "link" "ferry:key/release"
  fail call "openComic" as unavailable times 1
  tap "interrupt"
  tap "copy-go"
  expect state wakes == 1
  clock data
  tap "wake"
  clock data
  expect tree missing "link-via"
  expect name "copy-go" == "Open"
  expect state commands == "/openComic(false)"

test "waking keeps the comment draft and disarms both posting and retraction":
  size 390x844
  clock data
  tap "series-1"
  clock settle
  clock data
  tap "begin"
  clock settle
  clock data
  tap "reader-links"
  tap "reader-discuss"
  clock settle
  clock data
  tap "club-folder"
  answer call "chooseTalk" with {"key":"red","title":"Red"}
  answer call "readTalk" with {"group":"red","release":"r2","messages":[],"covered":0}
  type "talk-key" "red"
  tap "talk-choose"
  clock data
  tap "talk-compose"
  type "talk-by" "Owl"
  type "talk-say" "Hello"
  tap "talk-review"
  expect text "talk-post" == "Post to Red"
  tap "wake"
  clock data
  tap "wake"
  clock data
  expect tree missing "talk-post"
  expect enabled "talk-review"
  expect state commands == "/take/chooseTalk"
  tap "talk-review"
  expect text "talk-post" == "Post to Red"
  answer call "writeTalk" with {"group":"red","release":"r2","by":"A","retracted":false}
  answer call "readTalk" with {"group":"red","release":"r2","messages":[{"id":"2","by":"A","name":"Owl","say":"Hello","page":5,"votes":0,"release":"r2","state":"shown"}],"covered":0}
  tap "interrupt"
  tap "talk-post"
  expect state interruption == ""
  tap "wake"
  clock data
  tap "talk-retract-2"
  expect tree has "talk-confirm-retract"
  tap "wake"
  clock data
  tap "wake"
  clock data
  expect tree missing "talk-confirm-retract"
  expect tree has "talk-retract-2"
  tap "talk-retract-2"
  expect tree has "talk-confirm-retract"
  expect state commands == "/take/chooseTalk/writeTalk"
  answer call "writeTalk" with {"group":"red","release":"r2","by":"A","retracted":true}
  tap "interrupt"
  tap "talk-confirm-retract"
  expect state interruption == ""
  tap "wake"
  clock data
  expect state commands == "/take/chooseTalk/writeTalk/writeTalk"
test "a server address needs a fresh review before the first connection":
  size 390x844
  clock data
  tap "new"
  tap "servers-open"
  clock settle
  clock data
  tap "server-kind-Komga"
  type "server-address" "https://shelf.example"
  answer call "destination" with {"origin":"https://shelf.example","plain":false}
  tap "server-review-address"
  clock data
  expect tree has "server-go"
  tap "wake"
  clock data
  tap "wake"
  clock data
  expect tree missing "server-go"
  expect state address == "https://shelf.example"
  tap "interrupt"
  tap "server-review-address"
  expect state wakes == 3
  clock data
  expect tree missing "server-go"
  tap "wake"
  clock data
  expect tree missing "server-go"
  tap "change-address"
  tap "server-review-address"
  expect state address == "https://other.example"
  clock data
  expect tree missing "server-go"
  type "server-address" "https://shelf.example"
  tap "server-review-address"
  clock data
  expect state commands == "/destination/destination/destination/destination"
  tap "interrupt"
  tap "server-go"
  expect state interruption == ""
  tap "wake"
  clock data
  expect state commands == "/destination/destination/destination/destination/connect"
TEST
cd "$work"
"${EXACT:?Set EXACT to the Exact checkout}/target/release/exact" test --target macos
