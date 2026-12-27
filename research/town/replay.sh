#!/bin/sh
# Replay only the inputs that crossed into the container. Its state never comes back.
set -eu
cd "$(dirname "$0")"
image=$(cat image)
if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker load -i image.tar >/dev/null
fi
COPYFILE_DISABLE=1 tar -cf - ferry town.sh outage.sh Chapter.cbz |
  docker run --rm -i --network none --pull never --cap-add NET_ADMIN --cap-add SYS_ADMIN \
    --security-opt apparmor=unconfined --ulimit nofile=8192:8192 "$image" \
    sh -ec 'mkdir /town && cd /town && tar -xf - && exec timeout "$3" sh town.sh "$1" "$2"' \
    sh "$(cat homes)" "$(cat outage)" "$(cat limit)"
