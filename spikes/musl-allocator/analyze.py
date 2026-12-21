#!/usr/bin/env python3
"""Turns results/raw/{load,bench,build}.jsonl into the Markdown tables of
docs/spikes/musl-allocator.md.

Usage: analyze.py [--skip-reps 1]
Runs are stored in sweep order; the repetition number is the run's position
divided by the runs per repetition. --skip-reps drops leading repetitions
(the first one was disturbed by other work on the host)."""
import json
import statistics
import sys
from collections import defaultdict

SKIP = int(sys.argv[sys.argv.index("--skip-reps") + 1]) if "--skip-reps" in sys.argv else 0
ORDER = ["musl", "musl-mimalloc", "musl-jemalloc", "musl-dlmalloc", "glibc", "glibc-static"]
LABEL = {"musl": "musl (mallocng)", "musl-mimalloc": "musl + mimalloc", "musl-jemalloc": "musl + jemalloc",
         "musl-dlmalloc": "musl + dlmalloc", "glibc": "glibc, dynamic", "glibc-static": "glibc, static"}


def jl(path):
    try:
        return [json.loads(l) for l in open(path) if l.strip()]
    except FileNotFoundError:
        return []


def table(head, rows):
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    out += ["| " + " | ".join(str(c) for c in r) + " |" for r in rows]
    return "\n".join(out)


def med(xs):
    return statistics.median(xs) if xs else float("nan")


def ms(us):
    return f"{us / 1000:.1f}"


build = {r["variant"]: r for r in jl("results/raw/build.jsonl")}
print("## Build\n")
print(table(["Variant", "Server binary, MiB", "Shared libraries needed"],
            [[LABEL[v], f'{build[v]["server_bytes"] / 2**20:.2f}', build[v]["needed_libs"]] for v in ORDER if v in build]))

load = jl("results/raw/load.jsonl")
per_rep = len(ORDER) * 2 * 3
for i, r in enumerate(load):
    r["rep"] = i // per_rep
reps = sorted({r["rep"] for r in load if r["rep"] >= SKIP})
load = [r for r in load if r["rep"] >= SKIP]
groups = defaultdict(list)
for r in load:
    groups[(r["cpus"], r["rate"], r["variant"])].append(r)
print(f"\nRepetitions used: {len(reps)} (of {len(reps) + SKIP}); every cell is the median over them.\n")

for cpus in (1, 2):
    for rate in (200, 1000):
        print(f"\n## {cpus} CPU{'s' if cpus > 1 else ''}, {rate} messages per second (open loop)\n")
        rows = []
        for v in ORDER:
            g = groups.get((cpus, rate, v), [])
            if not g:
                continue
            bad = sum(1 for r in g if r["deliveries"] != r["deliveries_expected"] or r["dropped"])
            rows.append([LABEL[v], ms(med([r["lat_us"]["p50"] for r in g])), ms(med([r["lat_us"]["p99"] for r in g])),
                         ms(med([r["lat_us"]["p999"] for r in g])), ms(max(r["lat_us"]["max"] for r in g)),
                         f'{med([r["cpu_util"] for r in g]) * 100:.0f} %',
                         f'{med([r["cpu_us_per_msg"] for r in g]):.0f}',
                         f'{med([r["rss_kib"]["idle"] for r in g]) / 1024:.1f}',
                         f'{med([r["rss_kib"]["hwm"] for r in g]) / 1024:.1f}',
                         f'{med([r["rss_kib"]["settled"] for r in g]) / 1024:.1f}',
                         "none" if bad == 0 else f"{bad} runs"])
        print(table(["Allocator", "p50 ms", "p99 ms", "p99.9 ms", "max ms", "CPU", "CPU µs/msg",
                     "RSS idle MiB", "RSS peak MiB", "RSS after MiB", "Lost"], rows))

print("\n## Saturation (closed loop, 4 senders x 16 in flight)\n")
rows = []
for v in ORDER:
    cells = [LABEL[v]]
    for cpus in (1, 2):
        g = groups.get((cpus, 0, v), [])
        cells += [f'{med([r["msgs_per_s"] for r in g]):,.0f}' if g else "",
                  f'{med([r["cpu_util"] for r in g]) * 100:.0f} %' if g else "",
                  f'{med([r["rss_kib"]["hwm"] for r in g]) / 1024:.1f}' if g else ""]
    rows.append(cells)
print(table(["Allocator", "1 CPU msg/s", "1 CPU CPU", "1 CPU peak MiB", "2 CPUs msg/s", "2 CPUs CPU", "2 CPUs peak MiB"], rows))

bench = jl("results/raw/bench.jsonl")
if bench:
    print("\n## Microbenchmark: events per second, every allocation freed on another thread\n")
    cfgs = sorted({(r["cpus"], r["threads"]) for r in bench})
    rows = []
    base = {}
    for v in ORDER:
        cells = [LABEL[v]]
        for c in cfgs:
            xs = [r["events_per_s"] for r in bench if r["variant"] == v and (r["cpus"], r["threads"]) == c]
            m = med(xs)
            if v == "musl":
                base[c] = m
            cells.append(f"{m / 1e6:.2f} M" + (f" ({m / base[c]:.1f}x)" if v != "musl" and base.get(c) else ""))
        rows.append(cells)
    print(table(["Allocator"] + [f"{c} CPU, {t} threads" for c, t in cfgs], rows))
    rows = []
    for v in ORDER:
        rows.append([LABEL[v]] + [f'{med([r["hwm_kib"] for r in bench if r["variant"] == v and (r["cpus"], r["threads"]) == c]) / 1024:.1f}' for c in cfgs])
    print("\nPeak resident memory of the microbenchmark, MiB:\n")
    print(table(["Allocator"] + [f"{c} CPU, {t} threads" for c, t in cfgs], rows))
