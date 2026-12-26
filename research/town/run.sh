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
# Pass only the test inputs. No host mounts, published ports or outside network.
COPYFILE_DISABLE=1 tar -C "$work" -cf - ferry town.sh outage.sh Chapter.cbz |
  docker run --rm -i --network none --pull never --cap-add NET_ADMIN --cap-add SYS_ADMIN \
    --security-opt apparmor=unconfined --ulimit nofile=8192:8192 "$image" \
    sh -ec 'mkdir /town && cd /town && tar -xf - && exec timeout "$3" sh town.sh "$1" "$2"' sh "${2:-100}" "$outage" "$limit"
