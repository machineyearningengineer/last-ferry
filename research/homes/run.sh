#!/bin/sh
# Two homes behind routers of their own, in one container with no network of its own. Give it a Linux ferry that needs nothing
# from the system, for the kind of computer Docker runs on.
set -eu
here=$(dirname "$0")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "${1:?give the path to a Linux musl ferry}" "$work/ferry"
cp "$here/homes.sh" "$work/"
node "$here/../town/chapter.mjs" "$work/Chapter.cbz"
image=${HOMES_IMAGE:-$(docker build -q "$here")}
COPYFILE_DISABLE=1 tar --no-xattrs -C "$work" -cf - ferry homes.sh Chapter.cbz |
  docker run --rm -i --network none --pull never --cap-add NET_ADMIN --cap-add SYS_ADMIN --security-opt apparmor=unconfined \
    "$image" sh -ec 'mkdir /homes && cd /homes && tar -xf - && exec timeout 240 sh homes.sh'
