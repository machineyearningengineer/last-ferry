#!/bin/sh
set -eu
here=$(dirname "$0")
outage=${TOWN_OUTAGE:-0}
case "$outage" in ''|*[!0-9]*) echo "TOWN_OUTAGE must be 0 to 180 seconds" >&2; exit 1;; esac
[ "$outage" -le 180 ] || { echo "TOWN_OUTAGE must be 0 to 180 seconds" >&2; exit 1; }
limit=600
if [ "$outage" -gt 0 ]; then limit=900; fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "${1:?give the path to a Linux musl ferry}" "$work/ferry"
cp "$here/town.sh" "$here/outage.sh" "$work/"
node "$here/chapter.mjs" "$work/Chapter.cbz"
touch -t 202501010000 "$work/Chapter.cbz"
image=${TOWN_IMAGE:-$(docker build -q - < "$here/Dockerfile")}
# Pin even a locally tagged image. A saved replay must not pick up a different build.
docker image inspect --format '{{.Id}}' "$image" >"$work/image"
printf '%s\n' "${2:-100}" >"$work/homes"
printf '%s\n' "$outage" >"$work/outage"
printf '%s\n' "$limit" >"$work/limit"
cp "$here/replay.sh" "$work/"
if sh "$work/replay.sh"; then exit 0; else status=$?; fi
if [ -n "${TOWN_FAILURES:-}" ]; then
  mkdir -p "$TOWN_FAILURES"
  dest=$(mktemp -d "$TOWN_FAILURES/town.XXXXXX")
  cp -p "$work/"* "$dest/"
  printf '%s\n' "$status" >"$dest/status"
  printf 'Saved inputs for exit %s. Run sh "%s/replay.sh" to repeat.\n' "$status" "$dest" >&2
  docker image save -o "$dest/image.tar" "$(cat "$work/image")" ||
    echo "Could not save the image. Replay needs the same local image." >&2
fi
exit "$status"
