#!/usr/bin/env python3
"""Turns results/raw/*.jsonl into the Markdown tables of
docs/spikes/web-framework.md. Usage: analyze.py"""
import json
import statistics
from pathlib import Path

RAW = Path("results/raw")
APPS = ["vanilla", "preact", "solid", "svelte"]
LABEL = {"vanilla": "No framework", "preact": "Preact 11 + signals", "solid": "Solid 2", "svelte": "Svelte 5"}
CONFIGS = ["chromium", "chromium-4x", "firefox", "webkit"]


def jl(name):
    p = RAW / name
    return [json.loads(l) for l in open(p) if l.strip()] if p.exists() else []


def table(head, rows):
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    out += ["| " + " | ".join(str(c) for c in r) + " |" for r in rows]
    return "\n".join(out)


def med(xs):
    xs = [x for x in xs if x is not None]
    return statistics.median(xs) if xs else None


def f(x, d=1):
    return "" if x is None else f"{x:.{d}f}"


sizes = {r["app"]: r for r in jl("sizes.jsonl")}
print("## Size (first render: all JS and CSS)\n")
print(table(["App", "JS brotli, KB", "CSS brotli, KB", "Total brotli, KB", "JS gzip, KB", "JS raw, KB", "Inline script in HTML"],
            [[LABEL[a], f(sizes[a]["js"]["brotli"] / 1000), f(sizes[a]["css"]["brotli"] / 1000),
              f((sizes[a]["js"]["brotli"] + sizes[a]["css"]["brotli"]) / 1000), f(sizes[a]["js"]["gzip"] / 1000),
              f(sizes[a]["js"]["raw"] / 1000), "yes" if sizes[a]["html"]["inline_script"] else "no"] for a in APPS if a in sizes]))

csp = jl("csp.jsonl")
if csp:
    print("\n## Content-Security-Policy and Trusted Types\n")
    rows = []
    for a in APPS:
        cells = [LABEL[a]]
        for pol in ("strict", "named"):
            for cfg in ("chromium", "firefox", "webkit"):
                r = next((x for x in csp if x["app"] == a and x["policy"] == pol and x["config"] == cfg), None)
                if r is None:
                    cells.append("")
                elif r.get("error"):
                    cells.append("blocked (" + ", ".join(sorted({v["directive"] for v in r.get("violations", [])})) + ")")
                else:
                    cells.append("renders" + (f' ({len(r["violations"])} violations)' if r.get("violations") else ""))
        rows.append(cells)
    print(table(["App"] + [f"{p} / {c}" for p in ("strict", "named") for c in ("Chromium", "Firefox", "WebKit")], rows))

print("\n## Start-up: page start to message list on screen, ms (median)\n")
data = {c: jl(f"{c}.jsonl") for c in CONFIGS}
rows = []
for a in APPS:
    cells = [LABEL[a]]
    for c in CONFIGS:
        cold = med([r["startup"]["rendered_ms"] for r in data[c] if r["app"] == a and r["kind"] == "cold" and "startup" in r])
        warm = med([r["startup"]["rendered_ms"] for r in data[c] if r["app"] == a and r["kind"] == "warm" and "startup" in r])
        cells += [f(cold, 0), f(warm, 0)]
    rows.append(cells)
print(table(["App"] + [f"{c} {k}" for c in CONFIGS for k in ("cold", "warm")], rows))

c4 = jl("cold4g.jsonl")
if c4:
    print("\n## Chromium, 4x CPU slowdown, 9 Mbit/s and 150 ms RTT: ms (median)\n")
    print(table(["App", "Cold", "Warm"],
                [[LABEL[a], f(med([r["startup"]["rendered_ms"] for r in c4 if r["app"] == a and r["kind"] == "cold" and "startup" in r]), 0),
                  f(med([r["startup"]["rendered_ms"] for r in c4 if r["app"] == a and r["kind"] == "warm" and "startup" in r]), 0)] for a in APPS]))

SERIES = [("switch_idb", "Switch, first visit (IndexedDB)"), ("switch_mem", "Switch, in memory"),
          ("keystroke", "Keystroke"), ("live_open", "Live message, open channel"),
          ("live_other", "Live message, other channel"), ("send", "Optimistic send")]
for c in CONFIGS:
    full = [r for r in data[c] if r["kind"] == "full" and "full" in r]
    if not full:
        continue
    print(f"\n## Interaction, {c}: update ms median / p95; frame ms p95\n")
    rows = []
    for key, name in SERIES:
        cells = [name]
        for a in APPS:
            rs = [r["full"][key] for r in full if r["app"] == a]
            cells.append(f'{f(med([x["update"]["median"] for x in rs]), 2)} / {f(med([x["update"]["p95"] for x in rs]), 2)}; '
                         f'{f(med([x["frame"]["p95"] for x in rs]), 1)}')
        rows.append(cells)
    print(table(["Action"] + [LABEL[a] for a in APPS], rows))
    errs = [r for r in data[c] if r.get("error")]
    if errs:
        print(f"\nErrors in {c}: " + "; ".join(f'{r["app"]} {r["kind"]}: {r["error"]}' for r in errs))

mem = jl("memory.jsonl")
if mem:
    print("\n## Memory after the full run (Chromium, forced GC)\n")
    print(table(["App", "JS heap, MiB", "DOM elements"],
                [[LABEL[a], f(med([r["js_heap_bytes"] for r in mem if r["app"] == a]) / 2**20, 2) if med([r["js_heap_bytes"] for r in mem if r["app"] == a]) else "",
                  f(med([r["dom_nodes"] for r in mem if r["app"] == a]), 0)] for a in APPS]))
