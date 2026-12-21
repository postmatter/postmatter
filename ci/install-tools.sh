#!/bin/sh
# Install the pinned CI tools into .tools/bin (Linux x86-64 only).
#
# Each archive is checked against a SHA-256 recorded here, not one fetched
# alongside it, so a replaced release asset fails the build. To upgrade a
# tool, change its version and hash together in one reviewed commit.
set -eu

JUST_VERSION=1.60.0
JUST_SHA256=c8f0c3c43a4ad4061857a491dce23427f2828f24cff2ebb6dd8d8024ba79a131
RUMDL_VERSION=0.4.3
RUMDL_SHA256=e414f025a8577a63c4b635ecce610a40a28f3de7dc6a378f6ee08af5ae321431

root=$(cd "$(dirname "$0")/.." && pwd)
bin="$root/.tools/bin"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$bin"

fetch() { # url sha256 binary
    file="$tmp/$(basename "$1")"
    curl --proto '=https' --tlsv1.2 -sSfL -o "$file" "$1"
    echo "$2  $file" | sha256sum -c --quiet -
    tar -xzf "$file" -C "$tmp" "$3"
    install -m 0755 "$tmp/$3" "$bin/$3"
}

fetch "https://github.com/casey/just/releases/download/$JUST_VERSION/just-$JUST_VERSION-x86_64-unknown-linux-musl.tar.gz" \
    "$JUST_SHA256" just
fetch "https://github.com/rvben/rumdl/releases/download/v$RUMDL_VERSION/rumdl-v$RUMDL_VERSION-x86_64-unknown-linux-musl.tar.gz" \
    "$RUMDL_SHA256" rumdl

"$bin/just" --version
"$bin/rumdl" --version
