# Build and run image for docs/spikes/musl-allocator.md; nothing here ships.
FROM rust:1
RUN apt-get update && apt-get install -y --no-install-recommends musl-tools python3 \
 && rm -rf /var/lib/apt/lists/* && rustup target add aarch64-unknown-linux-musl
