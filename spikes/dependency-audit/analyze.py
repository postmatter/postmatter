#!/usr/bin/env python3
"""Turns results/raw/*.jsonl into the Markdown tables of
docs/spikes/dependency-audit.md. Usage: analyze.py [results/raw]"""
import json
import re
import sys
from pathlib import Path

RAW = Path(sys.argv[1] if len(sys.argv) > 1 else "results/raw")
VARIANTS = ["none", "tls-aws-lc", "tls-graviola", "tls-ring"]
LABEL = {"none": "No TLS provider", "tls-aws-lc": "aws-lc-rs",
         "tls-graviola": "graviola", "tls-ring": "ring"}
PROVIDER_CRATES = {"aws-lc-sys", "aws-lc-rs", "ring", "graviola", "rustls-graviola"}


def jl(name):
    return [json.loads(l) for l in open(RAW / name) if l.strip()]


def by_variant(rows, cmd=None):
    return {r["variant"]: r for r in rows if cmd is None or r["cmd"] == cmd}


def table(head, rows):
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    out += ["| " + " | ".join(str(c) for c in r) + " |" for r in rows]
    return "\n".join(out)


def mib(b):
    return f"{b / 2**20:.2f}"


def k(n):
    return f"{n:,}"


tree = by_variant(jl("tree.jsonl"))
build = by_variant(jl("build.jsonl"), "build")
root = by_variant(jl("build.jsonl"), "empty-root")
native = jl("native.jsonl")
deny = by_variant(jl("deny.jsonl"))

# Unsafe per runtime crate, from cargo-geiger's "used" counts.
unsafe = {}
for g in jl("geiger.jsonl"):
    rt = {x.replace(" v", "@") for x in tree[g["variant"]]["runtime"]}
    per = {}
    for p in g["packages"]:
        i = p["package"]["id"]
        key = f'{i["name"]}@{i["version"]}'
        if key not in rt:
            continue
        u = p["unsafety"]["used"]
        per[key] = {"items": sum(u[x]["unsafe_"] for x in u), "exprs": u["exprs"]["unsafe_"],
                    "forbids": p["unsafety"]["forbids_unsafe"]}
    unsafe[g["variant"]] = per

print("## Tree\n")
print(table(["Variant", "Crates compiled", "In the binary", "Build-only", "Proc macros",
             "Duplicate names", "`links` (C libraries)"],
            [[LABEL[v], tree[v]["crates_all"], tree[v]["crates_runtime"], tree[v]["crates_build_only"],
              len(tree[v]["proc_macros"]), len(tree[v]["duplicates"]),
              ", ".join(x.split()[0] for x in tree[v]["links"])] for v in VARIANTS]))

print("\n## Runtime crates reachable only through one direct dependency (no TLS provider)\n")
b = tree["none"]
un = unsafe["none"]
rows = []
for dep, only in sorted(b["only_via"].items(), key=lambda kv: -len(kv[1])):
    if not only:
        continue
    items = sum(un.get(x.replace(" v", "@"), {}).get("items", 0) for x in only)
    rows.append([f"`{dep}`", len(only), k(items)])
shared = set(b["runtime"]) - {x for v in b["only_via"].values() for x in v}
rows.append(["shared by two or more", len(shared),
             k(sum(un.get(x.replace(" v", "@"), {}).get("items", 0) for x in shared))])
print(table(["Direct dependency", "Crates only it brings", "Unsafe items in them"], rows))

print("\n## Non-Rust code and binary\n")
rows = []
for v in VARIANTS:
    lines = {}
    for n in native:
        if n["variant"] == v and not n["crate"].startswith("cc-"):
            lines[n["crate"].rsplit("-", 1)[0]] = sum(n["code"].values())
    a = build[v]["archives"]
    rows.append([LABEL[v],
                 ", ".join(f"{c} {k(n)}" for c, n in lines.items()),
                 ", ".join(f"{c} {mib(s)}" for c, s in a.items()),
                 mib(build[v]["bytes"]),
                 "none" if "no dynamic section" in build[v]["readelf_d"] else build[v]["readelf_d"],
                 "yes" if root[v]["ran"] else "no"])
print(table(["Variant", "C/C++/asm/Perl lines shipped", "C/asm archives built, MiB",
             "Static binary, MiB", "Dynamic section", "Runs in empty root"], rows))

print("\n## Unsafe (cargo-geiger, used code only)\n")
rows = []
for v in VARIANTS:
    per = unsafe[v]
    rows.append([LABEL[v], len(per), sum(1 for x in per.values() if x["items"]),
                 sum(1 for x in per.values() if x["forbids"]),
                 k(sum(x["items"] for x in per.values())),
                 k(sum(x["exprs"] for x in per.values())),
                 k(sum(x["items"] for c, x in per.items() if c.split("@")[0] in PROVIDER_CRATES))])
print(table(["Variant", "Runtime crates", "With unsafe", "`forbid(unsafe_code)`",
             "Unsafe items", "of which expressions", "In the TLS provider"], rows))

print("\nLargest (no TLS provider):\n")
top = sorted(unsafe["none"].items(), key=lambda kv: -kv[1]["items"])[:12]
print(table(["Crate", "Unsafe items", "Expressions"],
            [[c, k(x["items"]), k(x["exprs"])] for c, x in top]))

print("\n## cargo-deny\n")
print(table(["Variant", "Diagnostics"],
            [[LABEL[v], ", ".join(f"{k_} {n}" for k_, n in deny[v]["diagnostics"].items()
                                  if k_ != "None:None")] for v in VARIANTS]))

print("\n## cargo-vet\n")
vet = json.load(open(RAW / "vet.jsonl"))
diff, insp = [], []
for line in open(RAW / "vet-suggest.txt"):
    m = re.match(r"\s+cargo vet (diff|inspect) (\S+) .*?\s{2,}(\S.*)$", line)
    if not m:
        continue
    kind, crate, size = m.groups()
    if kind == "diff":
        n = sum(int(x) for x in re.findall(r"(\d+) (?:insertion|deletion)", size))
        diff.append((n, crate))
    else:
        insp.append((int(re.search(r"(\d+) lines", size).group(1)), crate))
total = sum(n for n, _ in diff + insp)
prov = {"aws-lc-sys", "aws-lc-rs", "ring", "graviola", "rustls-graviola", "libsqlite3-sys"}
print(table(["Measure", "Value"], [
    ["Crates in the graph (every target and feature)", vet["crates"]],
    ["Fully covered by the six imported audit sets", vet["crates"] - vet["unaudited_n"]],
    ["Unaudited, a diff from an audited version", f'{len(diff)} ({k(sum(n for n, _ in diff))} lines)'],
    ["Unaudited, never audited by anyone imported", f'{len(insp)} ({k(sum(n for n, _ in insp))} lines)'],
    ["Estimated backlog", f"{k(total)} lines"],
    ["  of which C-library and crypto-provider crates",
     k(sum(n for n, c in diff + insp if c in prov))],
    ["  of which `windows-sys` (never built for Linux)",
     k(sum(n for n, c in diff + insp if c == "windows-sys"))],
]))
