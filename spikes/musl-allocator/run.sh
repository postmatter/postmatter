#!/bin/sh
# Host driver for docs/spikes/musl-allocator.md. Builds every variant, then
# runs the server pinned to 1 or 2 CPUs with 1 GB and the load generator in a
# second container on other CPUs, over a Docker network. Raw results land in
# results/raw/.
#
# Usage: ./run.sh                build, then load and bench (about 90 minutes)
#        ./run.sh build|load|bench|smoke
set -eu
cd "$(dirname "$0")"
IMAGE=musl-allocator-spike NET=musl-allocator-net
VARIANTS=${VARIANTS:-"musl musl-mimalloc musl-jemalloc musl-dlmalloc glibc glibc-static"}
REPS=${REPS:-3}
mkdir -p results/raw

build() {
  docker build -q -t $IMAGE . > /dev/null
  docker run --rm -v "$PWD":/work -v musl-allocator-cargo:/usr/local/cargo/registry -w /work $IMAGE ./build.sh 2> /dev/null
}

# load <out> <variant> <cpus> <rate> [extra env...]
load() {
  out=$1 v=$2 cpus=$3 rate=$4; shift 4
  set0=0; [ "$cpus" = 2 ] && set0=0,1
  docker network inspect $NET > /dev/null 2>&1 || docker network create $NET > /dev/null
  docker rm -f alloc-server > /dev/null 2>&1 || true
  docker run -d --name alloc-server --network $NET --cpuset-cpus $set0 --memory 1g --memory-swap 1g \
    --tmpfs /tmp:size=512m -e WORKERS="$cpus" -v "$PWD/bin":/bin-spike:ro $IMAGE /bin-spike/"$v"/server > /dev/null
  sleep 1
  docker run --rm --network $NET --cpuset-cpus 4-9 -e SERVER=alloc-server:9000 -e RATE="$rate" \
    -e LABEL="$v cpus=$cpus" "$@" -v "$PWD/bin":/bin-spike:ro $IMAGE /bin-spike/glibc/loadgen \
    | python3 -c 'import json,sys; d=json.loads(sys.stdin.read()); d["cpus"]=int(sys.argv[1]); d["variant"]=sys.argv[2]; print(json.dumps(d))' "$cpus" "$v" >> "$out"
  docker rm -f alloc-server > /dev/null
}

bench() {
  out=results/raw/bench.jsonl; : > $out
  for rep in $(seq "$REPS"); do
    for cfg in 1:1 1:4 2:2 2:8 4:4 8:8; do
      cpus=${cfg%:*} threads=${cfg#*:}
      for v in $VARIANTS; do
        docker run --rm --cpuset-cpus "0-$((cpus - 1))" --memory 1g -e THREADS="$threads" -e DURATION=5 \
          -v "$PWD/bin":/bin-spike:ro $IMAGE /bin-spike/"$v"/allocbench |
          python3 -c 'import json,sys; d=json.loads(sys.stdin.read()); d.update(cpus=int(sys.argv[1]), variant=sys.argv[2], rep=int(sys.argv[3])); print(json.dumps(d))' "$cpus" "$v" "$rep" >> $out
      done
    done
  done
}

case ${1:-all} in
  build) build ;;
  smoke) # Short runs, appended: VARIANTS, CPUS and RATE pick what to run.
    for v in $VARIANTS; do
      load results/raw/smoke.jsonl "$v" "${CPUS:-1}" "${RATE:-200}" -e DURATION=5 -e WARMUP=2
    done ;;
  load) out=results/raw/load.jsonl; : > $out
    for rep in $(seq "$REPS"); do
      for cpus in 1 2; do
        for rate in 200 1000 0; do
          for v in $VARIANTS; do load $out "$v" $cpus $rate; done
        done
      done
    done ;;
  bench) bench ;;
  all) build; "$0" load; "$0" bench ;;
  *) echo "usage: $0 [build|load|bench|smoke]" >&2; exit 2 ;;
esac
