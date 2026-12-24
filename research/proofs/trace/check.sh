#!/bin/sh
# Copies chapters with the real program while everything goes wrong, then asks TLC whether Copy.tla allows what it did.
# Some of the stories are changed afterwards into things it must never do. Those have to be turned down.
# Build it first: cargo build --release -p ferry
set -eu
cd "$(dirname "$0")/.."
. ./tlc.sh
told="$work/stories"; mkdir -p "$told"; cp Copy.tla trace/Trace.tla trace/Trace.cfg "$told"
node ../../ferry/trace.mjs "$told"
(cd "$told" && tlc -metadir "$told/states" -config Trace.cfg Trace.tla) >"$told/log" 2>&1 || { tail -40 "$told/log"; exit 1; }
node ../../ferry/trace.mjs "$told" --read
