# Build from the repository root. This Rust 1.100.1 Alpine index covers amd64 and arm64.
ARG SOURCE_DATE_EPOCH=0
FROM rust:alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
WORKDIR /src
COPY . .
# The pinned builder already contains the native musl compiler. Avoid rustup fetching extra targets.
RUN apk add --no-cache g++ && version=$(awk -F'"' '/^channel =/ {print $2}' rust-toolchain.toml) && \
    rm rust-toolchain.toml && test "$(rustc -V | cut -d' ' -f2)" = "$version" && \
    RUSTFLAGS="--remap-path-prefix=/src=." cargo build --release --locked -p ferry && \
    mkdir -p /out/data /out/library /out/tmp && chmod 700 /out/data /out/library /out/tmp

# Normalize both file and directory times, including files from the source checkout.
RUN mkdir -p /out/etc/ssl/certs && cp target/release/ferry LICENSE /out/ && \
    cp /etc/ssl/certs/ca-certificates.crt /out/etc/ssl/certs/ && \
    chown 10001:10001 /out/data /out/library /out/tmp && find /out -exec touch -t 200001010000 {} +

FROM scratch
COPY --from=build /out/ /
ENV HOME=/data XDG_DATA_HOME=/data
USER 10001:10001
WORKDIR /library
VOLUME ["/data", "/library"]
ENTRYPOINT ["/ferry"]
CMD ["help"]
