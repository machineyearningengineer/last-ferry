# A town in one Linux container

One reachable ferry invites 100 homes. Each runs the real program with its own
empty folder, data directory and Linux network. Each router translates the same
private address to a different outside address and adds 20 ms of delay with a
100 Mbit/s limit on outgoing traffic.

All homes start copying together. Each gets one attempt, so only Ferry itself
can retry. Every copy must finish within three minutes, contain all 4 MiB of
the original pages in order and match the other archives byte for byte.

One home tries again on a separate 32 MiB filesystem with only 1 MiB free.
Ferry must report the space shortage and leave no visible archive. After the
test frees the reserved space, the same invitation must yield identical bytes.

Then one home shares. A neighbour must fail to copy through the closed router
and succeed with the same invitation once port forwarding is on.

## Run it

On x86-64 Ubuntu with Docker and Node 26, from the project root

```sh
target=x86_64-unknown-linux-musl
ferry/linux.sh "$target"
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

## Stop the original provider

For the second wave, set `TOWN_OUTAGE` to the minimum number of seconds to keep
the original off, from 1 to 180. The default, 0, runs the first wave, the disk check and
the closed-router check. The deadline is 10 minutes normally and 15 with an outage.

```sh
TOWN_OUTAGE=30 research/town/run.sh "target/$target/release/ferry" 100
```

Home 2 keeps sharing its copy. The other homes use fresh folders and identities
and ask both providers for the signed list with `copy --later`. The original
stops before anyone fetches pages. All 99 start `resume` together. Each archive
must match the first wave byte for byte. A separate late reader waits out the
requested interval before copying, so a quick burst can’t shorten the outage.
The router reports packet drops after the burst. A timeout while refreshing
the relay’s page list must leave the last list intact. Page requests that time
out without receiving anything use the usual bounded backoff. Each reader
still gets just one invocation of `resume`.

One more reader knows only the original. It must fail while the original is off,
keep its queue and leave no finished archive. Home 2 then stops as well. The
isolated reader must still fail safely. Restarting only the original with its
existing data must let the same queue finish with the same bytes. No new
invitation is issued. The generated pages and failure order are repeatable.
Keys and invitations are fresh each run.

Finally the original and a second server sit behind a single provider bridge.
Two readers queue both sources. Only one also knows Home 2. With the shared
uplink down and both servers still running, only the reader with the independent
route can finish. Restoring the uplink must let the other reader resume without
a new invitation. Both finished archives must match the first copy byte for byte.

[Town](../../.github/workflows/town.yml) runs by hand with 100 homes and a
30-second outage unless you choose another duration. [Ship](../../.github/workflows/ship.yml)
runs the original 100-home check before publishing either channel.

## Keep a failed case

Set `TOWN_FAILURES` to a local directory when running the test. A successful
run leaves nothing there. On a failed container run, Ferry prints a path to a
new directory with the exact Linux binary, chapter, scripts, image ID, image
archive, settings and original exit code. Keep the console output separately.
Only the inputs are copied. Keys, invitations and shelf data created inside the
container disappear with it.

```sh
TOWN_FAILURES="$PWD/target/town-failures" TOWN_OUTAGE=30 research/town/run.sh "target/$target/release/ferry" 100
```

Run `sh path/to/town.XXXXXX/replay.sh` on a trusted worker of the same
architecture. If the image is absent, the script restores it from the archive.
Only replay your own trusted cases. The same input and outage sequence can
produce different packet timing, identities and scheduling. Replaying a case
doesn't guarantee that a timing failure happens again.
