#!/bin/sh
# Host driver: builds the spike for Linux (glibc and static musl) in a
# container, then runs every sweep group in its own container limited to the
# reference hardware (1 CPU, 1 GB). Raw results land in results/raw/.
#
# Usage: ./run.sh            build and run everything
#        ./run.sh smoke      build and run one tiny group
set -eu
cd "$(dirname "$0")"
IMAGE=${IMAGE:-rust:1-slim}
PARALLEL=${PARALLEL:-4}
mkdir -p results/raw

in_container() {
  docker run --rm -v "$PWD":/work -v ws-memory-spike-cargo:/usr/local/cargo/registry \
    -w /work -e CARGO_TARGET_DIR=/work/target-linux "$@"
}

in_container "$IMAGE" sh -euc '
  musl=$(uname -m)-unknown-linux-musl
  rustup target add "$musl" >/dev/null
  cargo build --release --locked
  cargo build --release --locked --target "$musl"
  { rustc -Vv; uname -srm; ldd --version | head -1; } > results/env.txt
'
docker image inspect "$IMAGE" --format 'image: {{index .RepoDigests 0}}' >> results/env.txt

# name build runtime config ns runs ping window
groups() {
  if [ "${1:-}" = smoke ]; then
    echo 'smoke glibc multi default "10 50" 1 2 5'
    return
  fi
  # A: main sweep, every config.
  for c in default r16k r4k r16k-cap r4k-cap r4k-cap-w0; do
    echo "main-$c glibc multi $c \"100 400 1000 5000\" 3 5 12"
  done
  # B: build and runtime variants, the two extreme configs.
  for c in default r4k-cap; do
    echo "var-glibc-current-$c glibc current $c \"100 400 1000 5000\" 3 5 12"
    echo "var-musl-multi-$c musl multi $c \"100 400 1000 5000\" 3 5 12"
    echo "var-musl-current-$c musl current $c \"100 400 1000 5000\" 3 5 12"
  done
  # C: real heartbeat interval, long idle window, for idle CPU and traffic.
  for c in default r4k-cap; do
    echo "idle-$c glibc multi $c \"400 1000\" 3 30 120"
  done
}

groups "${1:-}" | xargs -P "$PARALLEL" -L 1 sh -euc '
  name=$1; shift
  docker run --rm --cpus 1 --memory 1g --memory-swap 1g --ulimit nofile=65536:65536 \
    -v "$PWD":/work:ro "$IMAGE" /work/sweep.sh "$@" > "results/raw/$name.jsonl.tmp"
  mv "results/raw/$name.jsonl.tmp" "results/raw/$name.jsonl"
  echo "done: $name" >&2
' sh
