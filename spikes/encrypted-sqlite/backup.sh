#!/bin/sh
# Runs inside the limited container, after the sweep: online backup, VACUUM
# INTO and rekeying on the big database, each followed by a check that the
# result opens with the key and not without it.
#
# Usage: backup.sh <messages>
set -eu
MESSAGES=$1
MC=/work/target-linux/all/release/encsqlite
out=/data/backup-out.db
clean() { rm -f "$out" "$out-wal" "$out-shm" "$out-journal"; }

for c in none chacha20 aegis; do
  db=/data/enc-$MESSAGES-$c.db
  cat "$db" > /dev/null
  clean; "$MC" backup "$db" "$c" "$out" "backup API"
  "$MC" verify "$out" "$c" "backup API"
  clean; "$MC" vacuum "$db" "$c" "$out" "VACUUM INTO"
  "$MC" verify "$out" "$c" "VACUUM INTO"
done

# Rekey works in place, so it gets a copy.
clean; cp /data/enc-$MESSAGES-none.db "$out"
"$MC" rekey "$out" none chacha20 "encrypt a plain database"
clean; cp /data/enc-$MESSAGES-chacha20.db "$out"
"$MC" rekey "$out" chacha20 chacha20 "rotate the key"
clean; cp /data/enc-$MESSAGES-chacha20.db "$out"
"$MC" rekey "$out" chacha20 none "decrypt"
"$MC" verify "$out" none "decrypt"
clean
