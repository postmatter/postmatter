#!/bin/sh
# Runs inside the container. Seeds the database if needed, then measures every
# configuration at every load, one after the other (they share one disk).
#
# Usage: sweep.sh <messages> <runs> <scale>
#   scale divides the sample counts (1 = full sweep, 10 = smoke test)
set -eu
MESSAGES=$1 RUNS=$2 SCALE=$3
BIN=/work/target-linux/release/sendpath
DB=/data/seed-$MESSAGES.db

if [ ! -f "$DB" ]; then
  "$BIN" seed "$DB.tmp" "$MESSAGES"
  mv "$DB.tmp" "$DB"
fi
echo "{\"env\":\"db\",\"messages\":$MESSAGES,\"db_bytes\":$(stat -c %s "$DB"),\"fs\":\"$(stat -f -c %T /data)\"}"
"$BIN" probe /data 2000
"$BIN" probe /data $((300 / SCALE)) 100

run=1
while [ "$run" -le "$RUNS" ]; do
  for cfg in "off 1" "normal 1" "normal 64" "full 1" "full 64"; do
    set -- $cfg
    for load in "10 600" "200 6000" "1000 20000" "flood 20000"; do
      set -- "$1" "$2" $load
      "$BIN" run "$DB" "$1" "$2" "$3" $(($4 / SCALE)) "$MESSAGES|$run"
    done
  done
  run=$((run + 1))
done
"$BIN" probe /data 2000
