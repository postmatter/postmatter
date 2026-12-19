#!/bin/sh
# Runs inside the limited container. Seeds one database per cipher if needed,
# then measures start-up, history, search and writes for each configuration,
# one after the other (they share one disk).
#
# Usage: sweep.sh <messages> <runs> <scale>
#   scale divides the sample counts (1 = full sweep, 10 = smoke test)
#
# Configurations: "stock" is rusqlite's bundled SQLite on the plain database;
# the others are SQLite3 Multiple Ciphers with no key, ChaCha20-Poly1305 and
# AEGIS-256.
set -eu
MESSAGES=$1 RUNS=$2 SCALE=$3
MC=/work/target-linux/all/release/encsqlite
STOCK=/work/target-linux/stock/release/encsqlite

for c in none chacha20 aegis; do
  db=/data/enc-$MESSAGES-$c.db
  if [ ! -f "$db" ]; then
    "$MC" seed "$db.tmp" "$c" "$MESSAGES"
    mv "$db.tmp" "$db"
  fi
done
echo "{\"cmd\":\"env\",\"messages\":$MESSAGES,\"fs\":\"$(stat -f -c %T /data)\"}"

run=1
while [ "$run" -le "$RUNS" ]; do
  for cfg in "stock none" "mc none" "mc chacha20" "mc aegis"; do
    set -- $cfg
    if [ "$1" = stock ]; then bin=$STOCK; else bin=$MC; fi
    c=$2 db=/data/enc-$MESSAGES-$2.db label="$1|$run"
    # Bring the file into the OS page cache as far as 1 GB allows, so the
    # read tests start from the same state for every configuration.
    cat "$db" > /dev/null
    i=0
    while [ "$i" -lt $((20 / SCALE + 1)) ]; do
      "$bin" open "$db" "$c" "$label"
      i=$((i + 1))
    done
    "$bin" history "$db" "$c" uniform $((2000 / SCALE)) "$label"
    "$bin" history "$db" "$c" uniform $((2000 / SCALE)) "$label|again"
    "$bin" history "$db" "$c" recent $((2000 / SCALE)) "$label"
    "$bin" search "$db" "$c" $((200 / SCALE)) "$label"
    "$bin" write "$db" "$c" normal 200 $((4000 / SCALE)) "$label"
    "$bin" write "$db" "$c" full 200 $((4000 / SCALE)) "$label"
    "$bin" write "$db" "$c" normal flood $((20000 / SCALE)) "$label"
    "$bin" write "$db" "$c" full flood $((5000 / SCALE)) "$label"
  done
  run=$((run + 1))
done
