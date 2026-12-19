#!/usr/bin/env bash
# Builds every WebAssembly variant and the TypeScript bundle into bench/, and
# writes their sizes to results/sizes.json. Needs: rustup target
# wasm32-unknown-unknown, wasm-bindgen-cli (same version as Cargo.lock),
# binaryen (wasm-opt), brotli, gzip, node with `npm install` done.
set -euo pipefail
cd "$(dirname "$0")"

PKG=bench/pkg
DIST=bench/dist
rm -rf "$PKG" "$DIST"
mkdir -p "$PKG" "$DIST" results

sizes=()

size_of() { # file -> raw gzip brotli
  local f=$1
  printf '%s %s %s' "$(wc -c <"$f" | tr -d ' ')" "$(gzip -9 -c "$f" | wc -c | tr -d ' ')" "$(brotli -q 11 -c "$f" | wc -c | tr -d ' ')"
}

record() { # name wasm js
  local name=$1 wasm=$2 js=$3
  read -r wr wg wb <<<"$(size_of "$wasm")"
  read -r jr jg jb <<<"$(size_of "$js")"
  sizes+=("{\"variant\":\"$name\",\"wasm\":{\"raw\":$wr,\"gzip\":$wg,\"brotli\":$wb},\"js\":{\"raw\":$jr,\"gzip\":$jg,\"brotli\":$jb}}")
  printf '%-22s wasm %8s raw %7s br   js %6s raw %6s br\n' "$name" "$wr" "$wb" "$jr" "$jb"
}

# crate, lib name, features, opt-level, wasm-opt level ("none" to skip)
build_wasm() {
  local crate=$1 lib=$2 features=$3 opt=$4 wopt=$5 name=$6
  local feat=()
  [[ -n $features ]] && feat=(--features "$features")
  CARGO_PROFILE_RELEASE_OPT_LEVEL=$opt CARGO_PROFILE_RELEASE_STRIP=false cargo build -q --release --target wasm32-unknown-unknown -p "$crate" ${feat[@]+"${feat[@]}"}
  local out=$PKG/$name
  wasm-bindgen --target web --out-dir "$out" --no-typescript --remove-name-section --remove-producers-section "target/wasm32-unknown-unknown/release/$lib.wasm"
  if [[ $wopt != none ]]; then
    # Features are read from the module's target_features section.
    wasm-opt "-O$wopt" --detect-features "$out/${lib}_bg.wasm" -o "$out/${lib}_bg.wasm"
  fi
  record "$name" "$out/${lib}_bg.wasm" "$out/$lib.js"
}

build_wasm hello hello "" z z hello-z
for opt in z s 3; do
  build_wasm web web_core "" "$opt" none "json-$opt-nowopt"
  build_wasm web web_core "" "$opt" "$opt" "json-$opt"
done
build_wasm web web_core swb z z swb-z
build_wasm web web_core swb 3 3 swb-3

# TypeScript core, minified like a production bundle.
npx esbuild ts/core.ts --bundle --format=esm --minify --target=es2022 --outfile="$DIST/ts-core.js" --log-level=warning
read -r tr tg tb <<<"$(size_of "$DIST/ts-core.js")"
sizes+=("{\"variant\":\"ts\",\"js\":{\"raw\":$tr,\"gzip\":$tg,\"brotli\":$tb}}")
printf '%-22s                         js %6s raw %6s br\n' ts "$tr" "$tb"

{
  printf '[\n'
  for i in "${!sizes[@]}"; do
    printf '  %s' "${sizes[$i]}"
    [[ $i -lt $((${#sizes[@]} - 1)) ]] && printf ','
    printf '\n'
  done
  printf ']\n'
} >results/sizes.json
