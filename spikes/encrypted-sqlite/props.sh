#!/bin/sh
# Runs inside the limited container: facts about the files on disk, keys,
# backups, rekeying and tampering on a small database, and the cost of
# deriving a key from a passphrase.
set -eu
MC=/work/target-linux/all/release/encsqlite
dir=/data/props
rm -rf "$dir" && mkdir -p "$dir"
for c in none chacha20 aegis; do
  "$MC" props "$dir" "$c"
done
for c in chacha20 aegis; do
  "$MC" kdf "$dir" "$c" 20
done
rm -rf "$dir"
