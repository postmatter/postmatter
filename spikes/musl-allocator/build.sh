#!/bin/sh
# Runs inside the image. Builds every variant into bin/<variant>/ and records
# binary sizes and linkage in results/raw/build.jsonl.
set -eu
cd "$(dirname "$0")"
M=aarch64-unknown-linux-musl G=aarch64-unknown-linux-gnu
export CC_aarch64_unknown_linux_musl=musl-gcc
mkdir -p bin results/raw
: > results/raw/build.jsonl
one() {
  name=$1 target=$2 features=$3 flags=$4
  start=$(date +%s)
  RUSTFLAGS="$flags" CARGO_TARGET_DIR=/work/target-linux/$name \
    cargo build -q --release --locked --target "$target" ${features:+--features "$features"}
  mkdir -p "bin/$name"
  for b in server loadgen allocbench; do cp "target-linux/$name/$target/release/$b" "bin/$name/"; done
  dyn=$(readelf -d "bin/$name/server" 2>&1 | grep -c NEEDED || true)
  echo "{\"cmd\":\"build\",\"variant\":\"$name\",\"target\":\"$target\",\"features\":\"$features\",\"seconds\":$(($(date +%s) - start)),\"server_bytes\":$(stat -c %s "bin/$name/server"),\"needed_libs\":$dyn}" >> results/raw/build.jsonl
}
one musl $M "" "-C target-feature=+crt-static"
one musl-mimalloc $M alloc-mimalloc "-C target-feature=+crt-static"
one musl-jemalloc $M alloc-jemalloc "-C target-feature=+crt-static"
one musl-dlmalloc $M alloc-dlmalloc "-C target-feature=+crt-static"
one glibc $G "" ""
one glibc-static $G "" "-C target-feature=+crt-static"
{ rustc -Vv; musl-gcc --version | head -1; ldd --version | head -1; uname -srm
  lib=$(rustc --print sysroot)/lib/rustlib/$M/lib/self-contained/libc.a
  echo "musl (bundled with Rust): $(strings "$lib" | grep -m1 -E '^1\.[0-9]+\.[0-9]+$'), malloc objects: $(ar t "$lib" | grep -E 'malloc|donate' | tr '\n' ' ')"; } > results/env.txt
