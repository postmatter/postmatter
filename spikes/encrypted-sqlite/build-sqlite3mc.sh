#!/bin/sh
# Runs inside the build container. Compiles the SQLite3 Multiple Ciphers
# amalgamation into vendor/lib-<variant>/libsqlite3.a with the same options
# rusqlite uses for its bundled SQLite, so the two builds are comparable.
#
# Usage: build-sqlite3mc.sh <variant> [cc]
#   all       every built-in cipher (upstream default)
#   two       ChaCha20-Poly1305 and AEGIS, plus AES-256-GCM, which has to stay:
#             with no AES-based cipher enabled the 2.8.0 amalgamation does not
#             compile (cipher_common.h is only pulled in from the AES block)
#   chacha20  only ChaCha20-Poly1305; kept to show that failure
set -eu
VARIANT=$1 CC=${2:-cc}
cd "$(dirname "$0")/vendor"

# From libsqlite3-sys 0.41.0 build.rs (bundled), plus what the cc crate adds
# in a release build.
FLAGS="-O3 -fPIC -ffunction-sections -fdata-sections -w
  -DSQLITE_CORE -DSQLITE_DEFAULT_FOREIGN_KEYS=1 -DSQLITE_ENABLE_API_ARMOR
  -DSQLITE_ENABLE_COLUMN_METADATA -DSQLITE_ENABLE_DBSTAT_VTAB
  -DSQLITE_ENABLE_FTS3 -DSQLITE_ENABLE_FTS3_PARENTHESIS -DSQLITE_ENABLE_FTS5
  -DSQLITE_ENABLE_JSON1 -DSQLITE_ENABLE_LOAD_EXTENSION=1 -DSQLITE_ENABLE_RTREE
  -DSQLITE_ENABLE_STAT4 -DSQLITE_SOUNDEX -DSQLITE_THREADSAFE=1 -DSQLITE_USE_URI
  -DHAVE_USLEEP=1 -DHAVE_ISNAN -D_POSIX_THREAD_SAFE_FUNCTIONS -DHAVE_LOCALTIME_R"

CIPHERS="AES_128_CBC AES_256_CBC CHACHA20 SQLCIPHER RC4 ASCON128 AEGIS AES256GCM"
only() {
  for c in $CIPHERS; do
    case " $* " in
      *" $c "*) echo "-DHAVE_CIPHER_$c=1" ;;
      *) echo "-DHAVE_CIPHER_$c=0" ;;
    esac
  done
}
case $VARIANT in
  all) EXTRA="" ;;
  two) EXTRA=$(only CHACHA20 AEGIS AES256GCM) ;;
  chacha20) EXTRA=$(only CHACHA20) ;;
  *) echo "unknown variant $VARIANT" >&2; exit 2 ;;
esac

out=lib-$VARIANT
mkdir -p "$out"
start=$(date +%s)
# shellcheck disable=SC2086
$CC $FLAGS $EXTRA -c src/sqlite3mc_amalgamation.c -o "$out/sqlite3.o"
rm -f "$out/libsqlite3.a"
ar rcs "$out/libsqlite3.a" "$out/sqlite3.o"
rm "$out/sqlite3.o"
echo "{\"cmd\":\"cbuild\",\"variant\":\"$VARIANT\",\"cc\":\"$($CC --version | head -1)\",\"seconds\":$(($(date +%s) - start)),\"lib_bytes\":$(stat -c %s "$out/libsqlite3.a")}"
