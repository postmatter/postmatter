#!/bin/sh
# Host driver: builds the spike for Linux in a container, then runs the sweep
# in one container limited to the reference hardware (1 CPU, 1 GB). The main
# group pins the container to one CPU, which is closest to a 1-vCPU machine;
# "quota" uses a one-CPU quota spread over all host CPUs instead, and "ckpt"
# repeats the main group with checkpoints moved to their own thread. The
# database lives on a Docker volume, not on a bind mount, so writes and
# fsyncs go to the Linux filesystem. Raw results land in results/raw/.
#
# Usage: ./run.sh                    build and run everything (about 110 minutes)
#        ./run.sh main|quota|ckpt    build and run one group
#        ./run.sh smoke              build and run a short sweep on a small database
set -eu
cd "$(dirname "$0")"
IMAGE=${IMAGE:-rust:1-slim}
mkdir -p results/raw

docker run --rm -v "$PWD":/work -v send-path-spike-cargo:/usr/local/cargo/registry \
  -w /work -e CARGO_TARGET_DIR=/work/target-linux "$IMAGE" sh -euc '
  cargo build --release --locked
  { rustc -Vv; uname -srm; ldd --version | head -1; } > results/env.txt
'
docker image inspect "$IMAGE" --format 'image: {{index .RepoDigests 0}}' >> results/env.txt

sweep() {
  name=$1 cpu=$2 checkpoint=$3; shift 3
  # shellcheck disable=SC2086
  docker run --rm $cpu -e SP_CHECKPOINT="$checkpoint" --memory 1g --memory-swap 1g \
    -v "$PWD":/work:ro -v send-path-spike-data:/data "$IMAGE" /work/sweep.sh "$@" \
    > "results/raw/$name.jsonl.tmp"
  mv "results/raw/$name.jsonl.tmp" "results/raw/$name.jsonl"
  echo "done: $name" >&2
}

case ${1:-all} in
  smoke) sweep smoke '--cpuset-cpus 0' auto 100000 1 10 ;;
  main) sweep main-5m-pinned '--cpuset-cpus 0' auto 5000000 3 1 ;;
  quota) sweep var-5m-quota '--cpus 1' auto 5000000 2 1 ;;
  ckpt) sweep ckpt-5m-pinned '--cpuset-cpus 0' thread 5000000 3 1 ;;
  all) "$0" main && "$0" quota && "$0" ckpt ;;
  *) echo "usage: $0 [smoke|main|quota|ckpt]" >&2; exit 2 ;;
esac
