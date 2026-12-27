#!/bin/sh
# Copy and repair chapters with the real program, then ask TLC which stories the models allow.
# Changed stories have to be turned down. Build first with cargo build --release -p ferry.
set -eu
cd "$(dirname "$0")/.."
. ./tlc.sh
check() {
  told="$work/$1"; mkdir -p "$told"; cp "$1.tla" "trace/$2.tla" "trace/$2.cfg" "$told"
  node "../../ferry/$3.mjs" "$told"
  (cd "$told" && tlc -metadir "$told/states" -config "$2.cfg" "$2.tla") >"$told/log" 2>&1 || { tail -40 "$told/log"; exit 1; }
  node ../../ferry/trace.mjs "$told" --read
}
check Copy Trace trace
check Mend MendTrace trace-mend
