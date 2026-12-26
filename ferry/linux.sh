#!/bin/sh
# Builds the Linux program people download: one file that borrows nothing from the system, so it runs on any of them.
# Scripts run on Luau, which is C++. Alpine's C++ library can go inside the file, and the `musl-gcc` other systems have
# can't build C++ at all. ferry/linux.sh aarch64-unknown-linux-musl, on that kind of computer
set -eu
cd "$(dirname "$0")/.."
image=rust:1.100.1-alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32
grep -q '"1.100.1"' rust-toolchain.toml || { echo "Use the same compiler here as in rust-toolchain.toml"; exit 1; }
docker run --rm --volume "$PWD:$PWD" --workdir "$PWD" --env RUSTUP_TOOLCHAIN=1.100.1 --env FERRY_VERSION \
  --env RUSTFLAGS="--remap-path-prefix=$PWD=." "$image" \
  sh -c 'apk add --no-cache g++ && cargo build --release --locked -p ferry --target "$1"' sh "$1"
