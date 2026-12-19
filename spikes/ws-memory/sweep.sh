#!/bin/sh
# Runs inside the measurement container. One (build, runtime, config) group:
# for every connection count and repetition, start a fresh server, run the
# client/sampler against it, stop the server. JSON lines go to stdout.
#
# Usage: sweep.sh <glibc|musl> <multi|current> <config> "<n ...>" <runs> <ping-secs> <window-secs>
set -eu
build=$1 runtime=$2 config=$3 ns=$4 runs=$5 ping=$6 window=$7

case $build in
  glibc) bin=/work/target-linux/release ;;
  musl)  bin=/work/target-linux/$(uname -m)-unknown-linux-musl/release ;;
  *) echo "unknown build $build" >&2; exit 2 ;;
esac

cap() { export WS_MAX_MSG=65536 WS_MAX_FRAME=65536; }
case $config in
  default)     ;;
  r16k)        export WS_READ_BUF=16384 ;;
  r4k)         export WS_READ_BUF=4096 ;;
  r16k-cap)    export WS_READ_BUF=16384; cap ;;
  r4k-cap)     export WS_READ_BUF=4096; cap ;;
  r4k-cap-w0)  export WS_READ_BUF=4096 WS_WRITE_BUF=0; cap ;;
  *) echo "unknown config $config" >&2; exit 2 ;;
esac
export WS_RUNTIME=$runtime WS_PING_SECS=$ping

for n in $ns; do
  for run in $(seq "$runs"); do
    "$bin/server" 2>/dev/null &
    pid=$!
    "$bin/client" ws://127.0.0.1:9001/ws "$pid" "$n" "$window" "$build|$runtime|$config|$ping|$run"
    kill "$pid"
    wait "$pid" 2>/dev/null || true
  done
done
