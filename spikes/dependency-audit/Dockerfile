# Audit tool image for docs/spikes/dependency-audit.md. Tools are built from
# source at pinned versions; nothing here ships.
FROM rust:1
RUN apt-get update && apt-get install -y --no-install-recommends musl-tools cmake clang \
 && rm -rf /var/lib/apt/lists/*
RUN rustup target add aarch64-unknown-linux-musl
RUN cargo install --locked cargo-geiger@0.14.0 \
 && cargo install --locked cargo-deny@0.22.3 \
 && cargo install --locked cargo-vet@0.10.5 \
 && cargo install --locked tokei@12.1.2 \
 && rm -rf /usr/local/cargo/registry
RUN apt-get update && apt-get install -y --no-install-recommends python3 \
 && rm -rf /var/lib/apt/lists/*
