#!/bin/sh
# Builds this crate and writes it into prototype/mldsa.js, as text, so any page can carry it without a second download.
# `make.sh check` only says whether the one that's there is still the right one.
set -eu
cd "$(dirname "$0")/../.."
cargo rustc -q -p ferry-mldsa --release --target wasm32v1-none --config 'profile.release.opt-level="s"' --config 'profile.release.lto=true' \
  --config 'profile.release.codegen-units=1' --config 'profile.release.panic="abort"' --config 'profile.release.overflow-checks=false'
new="// Made by prototype/mldsa/make.sh from prototype/mldsa/src/lib.rs. Don't edit it.
export const MLDSA = \"$(base64 < target/wasm32v1-none/release/ferry_mldsa.wasm | tr -d '\n=' | tr '+/' '-_')\""
[ "${1-}" = check ] || printf '%s\n' "$new" > prototype/mldsa.js
[ "$new" = "$(cat prototype/mldsa.js)" ] || { echo "prototype/mldsa.js is out of date. Run prototype/mldsa/make.sh"; exit 1; }
