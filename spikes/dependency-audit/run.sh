#!/bin/sh
# Host driver for docs/spikes/dependency-audit.md. Builds the tool image (pinned
# cargo-geiger, cargo-deny, cargo-vet, tokei) and runs every group inside it.
# Raw results land in results/raw/.
#
# Usage: ./run.sh            image, then every group (about 20 minutes)
#        ./run.sh <group>    one of: tree build geiger native deny vet
set -eu
cd "$(dirname "$0")"
IMAGE=dependency-audit-tools
docker build -q -t $IMAGE . > /dev/null
mkdir -p results/raw

in_box() {
  docker run --rm -v "$PWD":/work -v dependency-audit-cargo:/usr/local/cargo/registry \
    -e CARGO_HOME=/usr/local/cargo -w /work $IMAGE sh -euc "$1"
}

group() {
  case $1 in
    tree) in_box 'cargo fetch -q --locked && python3 tree.py aarch64-unknown-linux-musl > results/raw/tree.jsonl' ;;
    *) in_box "./audit.sh $1" ;;
  esac
}

if [ $# -gt 0 ]; then group "$1"; exit; fi
in_box '{ rustc -Vv; cargo geiger --version; cargo deny --version; cargo vet --version; tokei --version;
  musl-gcc --version | head -1; uname -srm; } > results/env.txt 2>&1'
for g in tree build geiger native deny vet; do echo "== $g"; group $g; done
