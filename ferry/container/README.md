# Run Ferry in a local container

Build from the top of a Last Ferry checkout with Docker and BuildKit on 64-bit Intel or ARM. The first build downloads the pinned Rust builder and the crates in `Cargo.lock`. It uses the version in `rust-toolchain.toml` and stops if the builder disagrees. The final image contains the Linux program, certificate roots for HTTPS and the licence. No shell or package manager is installed.

```sh
docker build --provenance=false -f ferry/container/Dockerfile -t ferry:local .
docker run --rm --network none ferry:local version
docker run --rm --network none ferry:local help
```

## Keep the same library across runs

Create two named volumes once. The library is ordinary comic files. The data volume holds your private key, spare code, reading history and index under `/data/ferry`. Keep it private and back it up separately from your books.

```sh
docker volume create ferry-data
docker volume create ferry-library
ferry_local() {
  docker run --rm --network none --read-only --cap-drop ALL --security-opt no-new-privileges \
    -v ferry-data:/data -v ferry-library:/library ferry:local "$@"
}
ferry_local look .
ferry_local shelf . --json
```

The working directory is `/library`, so `.` names your comics. Each command runs as UID and GID 10001. Docker fills new volumes with the image’s directory permissions. Reuse both mounts when you replace the image. Omitting them makes disposable volumes with `--rm`. To update, rebuild from the checkout you want and use the new image with those volumes.

To read an existing folder instead, replace `-v ferry-library:/library` with `--mount "type=bind,src=$HOME/Comics,dst=/library,readonly"`. The container user needs permission to read the folder. Scanning and reading progress work with a read-only library. Commands that add or repair files require a writable library.

These commands have no network access. They are for local CLI use. The browser link printed by `share` works only on the loopback interface inside the container. For browser reading or invitations, use the [native download](../../docs/downloads.md) on the machine with your library.

## Check a clean install

```sh
ferry/container/check.sh ferry:local
```

The check needs Docker and `jq`. It creates two temporary volumes, scans an empty shelf, adds a two-page test comic and opens a fresh container for every command. It verifies that the release, index, progress and bookmark survive, then removes the test volumes. It never mounts a personal library or starts a server. The [container workflow](../../.github/workflows/container.yml) runs the check on both Linux architectures and publishes nothing. Starting it manually also compares the two image IDs after rebuilding with the layer cache disabled.
