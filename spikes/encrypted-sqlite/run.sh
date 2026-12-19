#!/bin/sh
# Host driver. Fetches the SQLite3 Multiple Ciphers source, builds it and the
# spike for Linux in a container, then runs the measurements in a container
# limited to the reference hardware (1 CPU pinned, 1 GB, no swap). Databases
# live on a Docker volume, not a bind mount, so reads, writes and syncs go to
# the Linux filesystem. Raw results land in results/raw/.
#
# Usage: ./run.sh              fetch, build and run everything (about 35 minutes)
#        ./run.sh build        fetch and build only
#        ./run.sh smoke        short sweep on a small database
#        ./run.sh main         the sweep: seed, start-up, history, search, write
#        ./run.sh backup       backup, VACUUM INTO and rekey on the big database
#        ./run.sh props        facts about files, keys, backups and tampering
#        ./run.sh litestream   Litestream against a plain and an encrypted database
#        ./run.sh order        stock against the no-key build in reversed order, after main
set -eu
cd "$(dirname "$0")"
IMAGE=${IMAGE:-rust:1-slim}
LITESTREAM_IMAGE=${LITESTREAM_IMAGE:-litestream/litestream:latest}
MC=sqlite3mc-2.8.0-sqlite-3.54.1-amalgamation
MC_URL=https://github.com/utelle/SQLite3MultipleCiphers/releases/download/v2.8.0/$MC.zip
MC_SHA256=426d5f6c1800f6da21bb2f6b8c1ec8f7cd219b48bc4d54319859e5c345444c0f
VOLUME=encrypted-sqlite-spike-data
mkdir -p results/raw vendor

fetch() {
  [ -f vendor/src/sqlite3mc_amalgamation.c ] && return
  curl -fsSL -o "vendor/$MC.zip" "$MC_URL"
  echo "$MC_SHA256  vendor/$MC.zip" | shasum -a 256 -c -
  unzip -q -o "vendor/$MC.zip" -d vendor/src
}

build() {
  fetch
  docker run --rm -v "$PWD":/work -v encrypted-sqlite-spike-cargo:/usr/local/cargo/registry \
    -w /work "$IMAGE" sh -euc '
    [ -f Cargo.lock ] || cargo generate-lockfile
    : > results/raw/build.jsonl
    if ./build-sqlite3mc.sh chacha20 > /dev/null 2>&1; then only=compiles; else only="does not compile"; fi
    echo "{\"cmd\":\"cbuild\",\"variant\":\"chacha20 only\",\"result\":\"$only\"}" >> results/raw/build.jsonl
    for v in all two; do
      ./build-sqlite3mc.sh $v >> results/raw/build.jsonl
      SQLITE3_LIB_DIR=/work/vendor/lib-$v SQLITE3_INCLUDE_DIR=/work/vendor/src SQLITE3_STATIC=1 \
        CARGO_TARGET_DIR=/work/target-linux/$v cargo build --release --locked
    done
    CARGO_TARGET_DIR=/work/target-linux/stock cargo build --release --locked --features stock
    for v in stock all two; do
      echo "{\"cmd\":\"binary\",\"variant\":\"$v\",\"bytes\":$(stat -c %s target-linux/$v/release/encsqlite)}" >> results/raw/build.jsonl
    done
    { rustc -Vv; cc --version | head -1; uname -srm; ldd --version | head -1; } > results/env.txt
  '
  docker image inspect "$IMAGE" --format 'image: {{index .RepoDigests 0}}' >> results/env.txt
  echo "sqlite3mc: $MC.zip sha256 $MC_SHA256" >> results/env.txt
}

# One container, pinned to one CPU with 1 GB and no swap.
limited() {
  name=$1; shift
  docker run --rm --cpuset-cpus 0 --memory 1g --memory-swap 1g \
    -v "$PWD":/work:ro -v "$VOLUME":/data "$IMAGE" "$@" > "results/raw/$name.jsonl.tmp"
  mv "results/raw/$name.jsonl.tmp" "results/raw/$name.jsonl"
  echo "done: $name" >&2
}

litestream() {
  # Litestream and the writer run side by side on one volume, as two processes
  # would on one host. First a plain database (control), then an encrypted one.
  vol=encrypted-sqlite-spike-litestream
  out=results/litestream.txt
  docker image inspect "$LITESTREAM_IMAGE" > /dev/null 2>&1 || docker pull -q "$LITESTREAM_IMAGE"
  {
    docker run --rm "$LITESTREAM_IMAGE" version
    docker image inspect "$LITESTREAM_IMAGE" --format 'image: {{index .RepoDigests 0}}'
  } > "$out" 2>&1
  for cipher in none chacha20; do
    docker volume rm -f "$vol" > /dev/null
    echo "=== $cipher: create the database, start Litestream, write for 20 s ===" >> "$out"
    docker run --rm -v "$PWD":/work:ro -v "$vol":/data "$IMAGE" sh -euc "
      /work/target-linux/all/release/encsqlite seed /data/app.db $cipher 20000" >> "$out" 2>&1
    docker run -d --user 0 --name encsqlite-litestream -v "$PWD/litestream.yml":/etc/litestream.yml:ro \
      -v "$vol":/data "$LITESTREAM_IMAGE" replicate > /dev/null
    sleep 3
    docker run --rm -v "$PWD":/work:ro -v "$vol":/data "$IMAGE" sh -euc "
      /work/target-linux/all/release/encsqlite write /data/app.db $cipher normal 100 2000 litestream" >> "$out" 2>&1
    sleep 5
    docker stop encsqlite-litestream > /dev/null
    echo "--- litestream replicate log ---" >> "$out"
    docker logs encsqlite-litestream >> "$out" 2>&1
    docker rm encsqlite-litestream > /dev/null
    echo "--- litestream restore ---" >> "$out"
    docker run --rm --user 0 -v "$PWD/litestream.yml":/etc/litestream.yml:ro -v "$vol":/data \
      "$LITESTREAM_IMAGE" restore -o /data/restored.db /data/app.db >> "$out" 2>&1 \
      || echo "restore exited with an error" >> "$out"
    echo "--- original, then restored copy ---" >> "$out"
    docker run --rm -v "$PWD":/work:ro -v "$vol":/data "$IMAGE" sh -uc "
      /work/target-linux/all/release/encsqlite verify /data/app.db $cipher original
      /work/target-linux/all/release/encsqlite verify /data/restored.db $cipher restored
      ls -la /data /data/replica 2>&1 | head -40" >> "$out" 2>&1
  done
  docker volume rm -f "$vol" > /dev/null
  echo "done: litestream" >&2
}

case ${1:-all} in
  build) build ;;
  smoke) build; limited smoke /work/sweep.sh 100000 1 10; limited smoke-backup /work/backup.sh 100000 ;;
  main) build; limited main-5m /work/sweep.sh 5000000 3 1 ;;
  backup) limited backup-5m /work/backup.sh 5000000 ;;
  props) limited props /work/props.sh ;;
  litestream) litestream ;;
  order) limited order-check sh -euc '
      db=/data/enc-5000000-none.db; cat $db > /dev/null
      for run in 1 2 3; do
        /work/target-linux/all/release/encsqlite search $db none 60 "mc|$run"
        /work/target-linux/stock/release/encsqlite search $db none 60 "stock|$run"
        /work/target-linux/all/release/encsqlite history $db none uniform 2000 "mc|$run"
        /work/target-linux/stock/release/encsqlite history $db none uniform 2000 "stock|$run"
      done' ;;
  all) "$0" main && "$0" backup && "$0" props && "$0" litestream ;;
  *) echo "usage: $0 [build|smoke|main|backup|props|litestream|order]" >&2; exit 2 ;;
esac
