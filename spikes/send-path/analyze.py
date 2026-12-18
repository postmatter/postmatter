#!/usr/bin/env python3
"""Turns results/raw/*.jsonl into the Markdown tables in docs/spikes/send-path.md.

Each cell is the median over the runs of that cell; latencies in milliseconds.
"""
import glob
import json
import os
import statistics
import sys
from collections import defaultdict

LOADS = ["10", "200", "1000", "flood"]
CONFIGS = [("off", 1), ("normal", 1), ("normal", 64), ("full", 1), ("full", 64)]


def ms(us):
    v = us / 1000
    return f"{v:.2f}" if v < 10 else f"{v:.1f}" if v < 100 else f"{v:,.0f}"


def med(rows, key):
    return statistics.median(r[key] for r in rows)


def report(path):
    name = os.path.basename(path).removesuffix(".jsonl")
    cells = defaultdict(list)
    probes = []
    env = None
    for line in open(path):
        d = json.loads(line)
        if "probe" in d:
            probes.append(d)
        elif "env" in d:
            env = d
        else:
            cells[(d["sync"], d["batch"], d["load"])].append(d)
    runs = max(len(v) for v in cells.values())
    print(f"## {name}\n")
    if env:
        print(f"Database: {env['messages']:,} messages, {env['db_bytes'] / 2**20:,.0f} MiB, on {env['fs']}. {runs} runs per cell.\n")

    print("| fdatasync probe | Samples | p50, ms | p90, ms | p99, ms | Max, ms |")
    print("|---|---|---|---|---|---|")
    for i, p in enumerate(probes):
        when = "before" if i < len(probes) - 1 else "after"
        pace = "back to back" if p["interval_ms"] == 0 else f"one every {p['interval_ms']} ms"
        print(
            f"| {pace}, {when} the sweep | {p['count']:,} | {ms(p['fdatasync_p50_us'])} | {ms(p['fdatasync_p90_us'])} "
            f"| {ms(p['fdatasync_p99_us'])} | {ms(p['fdatasync_max_us'])} |"
        )
    print()

    for load in LOADS:
        title = "Flood (64 in flight)" if load == "flood" else f"{load} messages per second"
        print(f"### {title}\n")
        print("| synchronous | Group commit | Achieved msg/s | Mean batch | Send to delivered p50 | p99 | p99.9 | Max | Commit p50 | Commit p99 | Queue wait p99 |")
        print("|---|---|---|---|---|---|---|---|---|---|---|")
        for sync, batch in CONFIGS:
            rows = cells.get((sync, batch, load))
            if not rows:
                continue
            assert all(r["dropped"] == 0 for r in rows), "dropped events"
            print(
                f"| {sync.upper()} | {'up to 64' if batch > 1 else 'no'} | {med(rows, 'msgs_per_s'):,.0f} | {med(rows, 'mean_batch'):.1f} "
                f"| {ms(med(rows, 'total_p50_us'))} | {ms(med(rows, 'total_p99_us'))} | {ms(med(rows, 'total_p999_us'))} "
                f"| {ms(max(r['total_max_us'] for r in rows))} | {ms(med(rows, 'commit_p50_us'))} | {ms(med(rows, 'commit_p99_us'))} "
                f"| {ms(med(rows, 'wait_p99_us'))} |"
            )
        print()

    print("### Spread between runs, send to delivered p99, ms\n")
    print("| synchronous | Group commit | " + " | ".join(LOADS) + " |")
    print("|---|---|" + "---|" * len(LOADS))
    for sync, batch in CONFIGS:
        out = []
        for load in LOADS:
            rows = cells.get((sync, batch, load), [])
            out.append(" / ".join(ms(r["total_p99_us"]) for r in rows))
        print(f"| {sync.upper()} | {'up to 64' if batch > 1 else 'no'} | " + " | ".join(out) + " |")
    print()


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    paths = sys.argv[1:] or sorted(glob.glob(os.path.join(here, "results", "raw", "*.jsonl")))
    for p in paths:
        report(p)


if __name__ == "__main__":
    main()
