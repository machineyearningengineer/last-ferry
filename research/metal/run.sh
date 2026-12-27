#!/bin/sh
# Uses an exact image, so no local tag moves. Builds and runs in a throwaway container. Writes results.txt, hostile.txt and store.txt.
cd "$(dirname "$0")" && docker run --rm --platform linux/arm64 ${CACHE:+-v $CACHE:/tmp/t} -v "$PWD":/out -v /store rust@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d sh -c '
mkdir /build && cp -r /out/Cargo.toml /out/src /build && cd /build && CARGO_TARGET_DIR=/tmp/t cargo build -q --release || exit 1
status=0
if [ "$#" = 0 ] || [ "$1" = metal ]; then
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout /tmp/k.pem -out /tmp/c.pem -days 2 -subj /CN=localhost -addext subjectAltName=DNS:localhost -addext basicConstraints=critical,CA:FALSE 2>/dev/null || exit 1
  /tmp/t/release/metal > /out/results.txt 2>&1 || status=$?
  rm -rf /store/* || exit 1
fi
if [ "$#" = 0 ] || [ "$1" = rest ]; then
  /tmp/t/release/store > /out/store.txt 2>&1 & store_pid=$!
  /tmp/t/release/hostile > /out/hostile.txt 2>&1 & hostile_pid=$!
  wait "$store_pid" || status=$?
  wait "$hostile_pid" || status=$?
fi
exit "$status"' sh "$@"
