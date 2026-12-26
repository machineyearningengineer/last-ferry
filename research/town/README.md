# A town in one Linux container

One reachable ferry invites 100 homes. Each runs the real program with its own
empty folder, data directory and Linux network. Each router translates the same
private address to a different outside address and adds 20 ms of delay with a
100 Mbit/s limit on outgoing traffic.

All homes start copying together. Each gets one attempt, so only Ferry itself
can retry. Every copy must finish within three minutes, contain all 4 MiB of
the original pages in order and match the other archives byte for byte.

Then one home shares. A neighbour must fail to copy through the closed router
and succeed with the same invitation once port forwarding is on.

## Run it

On x86-64 Ubuntu with Docker, Node 26, Rust and musl-tools, from the project root

```sh
target=x86_64-unknown-linux-musl
rustup target add "$target"
CC=musl-gcc cargo build --locked --release -p ferry --target "$target"
research/town/run.sh "target/$target/release/ferry" 100
```

Use 2 for a quick check or 50 to repeat the smaller crowd. On another machine,
supply a Linux musl binary for the Docker host’s architecture. Set
`TOWN_IMAGE` to an existing image built from [Dockerfile](Dockerfile) to run offline.

The container has no outside network or host mounts. It needs NET_ADMIN for
routers and SYS_ADMIN for namespaces, with Docker’s AppArmor profile disabled.
Run only trusted builds on a disposable Linux worker. The test uses generated
pages, temporary identities and documentation addresses. Docker removes the
container and all its networks when the test ends.

[Town](../../.github/workflows/town.yml) runs nightly at 01:20 UTC, on version
tags and by hand. Run it on the candidate commit and check it passed before
tagging a release. The separate tag run alone cannot hold up publication.
