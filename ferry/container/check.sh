#!/bin/sh
# A new container on every call, two fresh volumes, no ports or network.
set -eu
cd "$(dirname "$0")/../.."
image=${1:?Give the name of a local Ferry image}
work=$(mktemp -d)
library= data= seed=
cleanup() {
  set +e
  if [ -n "$seed" ]; then docker rm -v "$seed" >/dev/null; fi
  if [ -n "$library" ]; then docker volume rm "$library" >/dev/null; fi
  if [ -n "$data" ]; then docker volume rm "$data" >/dev/null; fi
  rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 1' INT TERM HUP
test "$(docker image inspect --format '{{.Config.User}}' "$image")" = 10001:10001
library=$(docker volume create)
data=$(docker volume create)
run() {
  docker run --pull=never --rm --network none --read-only --cap-drop ALL --security-opt no-new-privileges \
    --mount "type=volume,src=$library,dst=/library" --mount "type=volume,src=$data,dst=/data" "$image" "$@"
}
run version
run > "$work/help"
grep -q 'ferry ACTION FOLDER' "$work/help"
run look . --json > "$work/clean"
jq -e '.works == 0 and .troubles == []' "$work/clean" >/dev/null

# The app has no shell. Copy two test pictures through a stopped container.
mkdir "$work/Book"
cp ferry/page.jpg "$work/Book/1.jpg"
cp ferry/page.jpg "$work/Book/2.jpg"
chmod 755 "$work/Book"
chmod 644 "$work/Book/"*.jpg
# Ferry deliberately reads files written in the last two seconds again on the next pass.
touch -t 202001010000 "$work/Book/"*.jpg
seed=$(docker create --pull=never --network none -v "$library:/library" -v "$data:/data" "$image")
docker cp "$work/Book" "$seed:/library/"
docker rm -v "$seed" >/dev/null
seed=
run look . --json > "$work/scanned"
jq -e '.works == 1 and .pages == 2 and .troubles == []' "$work/scanned" >/dev/null
run shelf . --json > "$work/shelf"
release=$(jq -er '.works[0] | select(.title == "Book" and .opens and .page == null) | .release | select(test("^[0-9a-f]{64}$"))' "$work/shelf")
run read "$release" . --page 1 > /dev/null
run mark "$release" . --page 2 > /dev/null
run pages "$release" . --json > "$work/reopened"
jq -e '.page == 1 and .done == false and .marks == [2] and (.pages | length == 2)' "$work/reopened" >/dev/null
run look . --json > "$work/again"
jq -e '.works == 1 and .pages == 2 and .files_read == 0 and .troubles == []' "$work/again" >/dev/null
echo "Fresh install passed. New containers kept both pictures, the signed release, the index, progress and a bookmark."
