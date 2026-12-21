#!/usr/bin/env python3
"""Dependency-tree facts for each variant, from `cargo metadata`.

Usage: tree.py <target-triple> [variant ...]   (variant "none" = no TLS feature)
Writes one JSON object per variant to stdout (results/raw/tree.jsonl).

Counts follow normal and build edges and skip dev edges. "Runtime" crates are
those reachable from the root through normal edges only: code that ends up in
the binary. Build-only crates (build scripts, proc macros and what they use)
run on the build machine and are reported apart.
"""
import json
import subprocess
import sys
from collections import defaultdict

TARGET = sys.argv[1]
VARIANTS = sys.argv[2:] or ["none", "tls-aws-lc", "tls-graviola", "tls-ring"]


def cargo(variant, *args):
    cmd = ["cargo", *args, "-q", "--locked"]
    if variant != "none":
        cmd += ["--features", variant]
    return subprocess.check_output(cmd, text=True)


def graph(variant, edges):
    """Edges from `cargo tree --prefix depth`, which uses the same feature
    resolver as the build (`cargo metadata`'s resolve does not, and lists
    crates the build never compiles)."""
    out = cargo(variant, "tree", "--target", TARGET, "-e", edges,
                "--prefix", "depth", "--format", "{p}|{l}")
    adj, stack, proc_macro, licence = defaultdict(set), [], set(), {}
    root = None
    for line in out.splitlines():
        i = 0
        while line[i].isdigit():
            i += 1
        depth, rest = int(line[:i]), line[i:]
        pm = "(proc-macro)" in rest
        rest = rest.replace(" (proc-macro)", "").replace(" (*)", "")
        pkg, lic = rest.split("|", 1)
        nv = " ".join(pkg.split()[:2])
        licence[nv] = lic.strip() or "(file)"
        if pm:
            proc_macro.add(nv)
        del stack[depth:]
        if depth == 0:
            root = nv
        else:
            adj[stack[-1]].add(nv)
        stack.append(nv)
    return root, adj, proc_macro, licence


def reach(adj, root, stop=frozenset(), skip_root_dep=None):
    seen, todo = set(), [root]
    while todo:
        n = todo.pop()
        if n in seen:
            continue
        seen.add(n)
        if n in stop and n != root:
            continue
        for d in adj[n]:
            if n == root and d == skip_root_dep:
                continue
            todo.append(d)
    return seen - {root}


def run(variant):
    md = json.loads(cargo(variant, "metadata", "--format-version", "1",
                          "--filter-platform", TARGET))
    pkgs = {f'{p["name"]} v{p["version"]}': p for p in md["packages"]}
    root, adj_all, pm, licence = graph(variant, "normal,build")
    _, adj_n, _, _ = graph(variant, "normal")
    allc = reach(adj_all, root)
    # Runtime: normal edges, not descending into proc macros (host code).
    runtime = reach(adj_n, root, stop=pm) - pm

    def name(nv):
        return nv.split()[0]

    def has_build_rs(nv):
        return any("custom-build" in t["kind"] for t in pkgs[nv]["targets"])

    only_via = {}
    for d in sorted(adj_n[root]):
        if d in pm:
            continue
        without = reach(adj_n, root, stop=pm, skip_root_dep=d) - pm
        only_via[name(d)] = sorted(runtime - without)

    by_name = defaultdict(set)
    for nv in allc:
        by_name[name(nv)].add(nv.split()[1])
    dups = {k: sorted(v) for k, v in sorted(by_name.items()) if len(v) > 1}

    licences = defaultdict(int)
    for nv in runtime:
        licences[licence[nv]] += 1

    return {
        "cmd": "tree",
        "variant": variant,
        "target": TARGET,
        "crates_all": len(allc),
        "crates_runtime": len(runtime),
        "crates_build_only": len(allc - runtime),
        "proc_macros": sorted(pm),
        "build_scripts_runtime": sorted(nv for nv in runtime if has_build_rs(nv)),
        "links": sorted(f'{nv} ({pkgs[nv]["links"]})' for nv in allc if pkgs[nv].get("links")),
        "duplicates": dups,
        "only_via": only_via,
        "licences_runtime": dict(sorted(licences.items(), key=lambda kv: -kv[1])),
        "runtime": sorted(runtime),
        "all": sorted(allc),
    }


for v in VARIANTS:
    print(json.dumps(run(v)))
