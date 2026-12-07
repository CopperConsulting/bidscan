# syntax=docker/dockerfile:1
# bidscan — single-binary Rust CLI (standard library only, no external
# crates, no network access at runtime). No secrets, keys, or
# credentials anywhere in this image. The same file serves Docker and
# Podman; no compose file (single-binary CLI).
FROM rust:1.100-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN useradd -m -u 10001 bidscan
WORKDIR /app
COPY --from=builder /build/target/release/bidscan /usr/local/bin/bidscan
COPY data ./data
USER bidscan
ENTRYPOINT ["bidscan"]
