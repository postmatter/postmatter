#!/bin/sh
# Runs inside the tool container (see Dockerfile and run.sh). One group per
# call; each appends JSON lines to results/raw/<group>.jsonl.
#
# Usage: audit.sh build|geiger|native|deny|vet [variant ...]
set -eu
cd "$(dirname "$0")"
T=aarch64-unknown-linux-musl
GROUP=$1; shift
VARIANTS=${*:-none tls-aws-lc tls-graviola tls-ring}
export CC_aarch64_unknown_linux_musl=musl-gcc
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C target-feature=+crt-static"
mkdir -p results/raw

feat() { [ "$1" = none ] && echo "" || echo "--features $1"; }
json_str() { python3 -c 'import json,sys; print(json.dumps(sys.stdin.read().strip()))'; }

case $GROUP in
build)
  # Static release build per variant: size, linkage, C/asm archives made by
  # build scripts (the non-Rust code that is actually compiled in).
  : > results/raw/build.jsonl
  for v in $VARIANTS; do
    dir=/work/target-linux/$v; rm -rf "$dir"
    start=$(date +%s)
    # shellcheck disable=SC2046
    CARGO_TARGET_DIR=$dir cargo build -q --release --locked --target $T $(feat "$v")
    secs=$(($(date +%s) - start))
    bin=$dir/$T/release/candidate
    dyn=$(readelf -d "$bin" 2>&1 | grep -v "^$" | head -1 | json_str)
    interp=$(readelf -l "$bin" | grep -c INTERP || true)
    archives=$(find "$dir/$T/release/build" -path '*/out/*' -name '*.a' -printf '%s %p\n' |
      python3 -c '
import json, re, sys
out = {}
for line in sys.stdin:
    size, path = line.split(" ", 1)
    # build/<crate>/<hash>/out (current cargo) or build/<crate>-<hash>/out
    m = re.search(r"/build/([^/]+?)(?:/|-)[0-9a-f]{16}/", path)
    crate = m.group(1)
    out[crate] = out.get(crate, 0) + int(size)
print(json.dumps(out))')
    echo "{\"cmd\":\"build\",\"variant\":\"$v\",\"seconds\":$secs,\"bytes\":$(stat -c %s "$bin"),\"readelf_d\":$dyn,\"interp\":$interp,\"archives\":$archives}" >> results/raw/build.jsonl
    # Prove it runs with nothing from the host: copy into an empty root.
    root=$(mktemp -d); cp "$bin" "$root/candidate"
    if chroot "$root" /candidate > /dev/null 2>&1; then ok=true; else ok=false; fi
    rm -rf "$root"
    echo "{\"cmd\":\"empty-root\",\"variant\":\"$v\",\"ran\":$ok}" >> results/raw/build.jsonl
  done
  ;;
geiger)
  # cargo-geiger builds for the host (aarch64 Linux, glibc); the crate set
  # matches the musl target for this tree (checked against tree.jsonl).
  : > results/raw/geiger.jsonl
  for v in $VARIANTS; do
    # shellcheck disable=SC2046
    CARGO_TARGET_DIR=/work/target-linux/geiger-$v cargo geiger --locked --output-format Json \
      $(feat "$v") 2> "results/raw/geiger-$v.log" |
      python3 geiger_compact.py "$v" \
      >> results/raw/geiger.jsonl || echo "{\"cmd\":\"geiger\",\"variant\":\"$v\",\"error\":true}" >> results/raw/geiger.jsonl
    # Keep only what the log says about files geiger could not read.
    grep -E "Failed to parse|not scanned" "results/raw/geiger-$v.log" > "results/raw/geiger-$v.tmp" || true
    mv "results/raw/geiger-$v.tmp" "results/raw/geiger-$v.log"
  done
  ;;
native)
  # Lines of C, C++ and assembly shipped in each crate of the tree (all
  # files in the package, whether compiled or not).
  : > results/raw/native.jsonl
  reg=$(ls -d "$CARGO_HOME"/registry/src/*/ | head -1)
  for v in $VARIANTS; do
    python3 -c '
import json, sys
for l in open("results/raw/tree.jsonl"):
    d = json.loads(l)
    if d["variant"] == sys.argv[1]:
        print("\n".join(x.replace(" v", "-", 1) for x in d["all"]))' "$v" |
    while read -r crate; do
      [ -d "$reg$crate" ] || continue
      tokei -o json -t 'C,C Header,C++,C++ Header,Assembly,GNU Style Assembly,Perl' "$reg$crate" |
        python3 -c '
import json, sys
d = json.load(sys.stdin)
code = {k: v["code"] for k, v in d.items() if k != "Total" and v["code"]}
if code:
    print(json.dumps({"cmd": "native", "variant": sys.argv[1], "crate": sys.argv[2], "code": code}))' "$v" "$crate"
    done >> results/raw/native.jsonl
  done
  ;;
deny)
  : > results/raw/deny.jsonl
  for v in $VARIANTS; do
    # shellcheck disable=SC2046
    cargo deny --locked --format json $(feat "$v") --target $T check 2> "results/raw/deny-$v.log" || true
    python3 -c '
import json, sys
n = {}
for line in open(sys.argv[2]):
    try:
        d = json.loads(line)
    except ValueError:
        continue
    f = d.get("fields", {})
    key = "%s:%s" % (f.get("severity"), f.get("code"))
    n[key] = n.get(key, 0) + 1
print(json.dumps({"cmd": "deny", "variant": sys.argv[1], "diagnostics": n}))' "$v" "results/raw/deny-$v.log" >> results/raw/deny.jsonl
  done
  ;;
vet)
  # How much of the tree is already audited by well-known public audit sets.
  # cargo-vet covers every feature and target of the graph, so the TLS
  # variants make no difference here: it runs once, over all of them.
  w=$(mktemp -d); cp -r Cargo.toml Cargo.lock src "$w"/
  (cd "$w" && cargo vet init > /dev/null 2>&1 && cp supply-chain/config.toml config-init.toml &&
    cat /work/vet-imports.toml >> supply-chain/config.toml &&
    cargo vet regenerate imports > /dev/null 2>&1 &&
    cargo vet regenerate exemptions > /dev/null 2>&1; true)
  # After init every crate is an exemption; after importing audits, the
  # exemptions left are the crates nobody in those sets has audited.
  python3 - "$w" <<'EOF' > results/raw/vet.jsonl
import json, sys, tomllib
w = sys.argv[1]
total = tomllib.load(open(f"{w}/config-init.toml", "rb")).get("exemptions", {})
ex = tomllib.load(open(f"{w}/supply-chain/config.toml", "rb")).get("exemptions", {})
print(json.dumps({"cmd": "vet", "crates": len(total), "unaudited": sorted(ex),
                  "unaudited_n": len(ex), "audited": sorted(set(total) - set(ex))}))
EOF
  (cd "$w" && cargo vet suggest 2>&1) > results/raw/vet-suggest.txt || true
  rm -rf "$w"
  ;;
*) echo "unknown group $GROUP" >&2; exit 2 ;;
esac
