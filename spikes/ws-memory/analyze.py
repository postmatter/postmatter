#!/usr/bin/env python3
"""Summarise results/raw/*.jsonl as Markdown tables on stdout.

Per-connection cost is the least-squares slope of server RSS over the
connection count, using every run plus each run's own zero-connection
baseline. Standard library only.
"""
import glob
import json
import os
import statistics
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
PHASES = ["connected", "after_msg", "after_heartbeat"]
CLK_TCK = 100  # Linux USER_HZ


def load():
    """{(sweep, build, runtime, config, ping): {phase: [(n, row), ...]}}"""
    groups = defaultdict(lambda: defaultdict(list))
    for path in sorted(glob.glob(os.path.join(HERE, "results", "raw", "*.jsonl"))):
        sweep = os.path.basename(path).split("-")[0]
        with open(path) as f:
            for line in f:
                row = json.loads(line)
                build, runtime, config, ping, _run = row["label"].split("|")
                key = (sweep, build, runtime, config, int(ping))
                groups[key][row["phase"]].append((row["n"], row))
    return groups


def fit(points):
    """Least-squares (slope, intercept) of y over x."""
    xs, ys = zip(*points)
    mx, my = statistics.fmean(xs), statistics.fmean(ys)
    sxx = sum((x - mx) ** 2 for x in xs)
    slope = sum((x - mx) * (y - my) for x, y in points) / sxx
    return slope, my - slope * mx


def slope_kib(phases, phase, field="rss_kb"):
    points = [(0, r[field]) for _, r in phases["baseline"]]
    points += [(n, r[field]) for n, r in phases[phase]]
    return fit(points)[0]


def at(phases, phase, n, field="rss_kb"):
    return [r[field] for m, r in phases[phase] if m == n]


def mb(kb):
    return f"{kb / 1024:.1f}"


def med_range_mb(values):
    if not values:
        return "–"
    return f"{mb(statistics.median(values))} ({mb(min(values))}–{mb(max(values))})"


def memory_table(groups, sweeps, with_variant):
    head = ["Config"]
    if with_variant:
        head = ["Build", "Runtime"] + head
    head += [
        "Baseline RSS, MB",
        "KiB/conn connected",
        "KiB/conn after message",
        "KiB/conn after heartbeats",
        "KiB/conn, anonymous only",
        "RSS at 400, MB",
        "RSS at 1,000, MB",
        "RSS at 5,000, MB",
        "RSS after disconnect from 5,000, MB",
    ]
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for key in sorted(groups):
        sweep, build, runtime, config, _ping = key
        if sweep not in sweeps:
            continue
        p = groups[key]
        cells = [f"`{config}`"]
        if with_variant:
            cells = [build, runtime] + cells
        cells.append(med_range_mb([r["rss_kb"] for _, r in p["baseline"]]))
        cells += [f"{slope_kib(p, ph):.1f}" for ph in PHASES]
        cells.append(f"{slope_kib(p, 'after_heartbeat', 'anon_kb'):.1f}")
        cells += [med_range_mb(at(p, "after_heartbeat", n)) for n in (400, 1000, 5000)]
        cells.append(med_range_mb(at(p, "after_disconnect", 5000)))
        print("| " + " | ".join(cells) + " |")
    print()


def idle_table(groups):
    head = [
        "Config",
        "Connections",
        "Ping interval, s",
        "Window, s",
        "Server CPU, % of one core",
        "Loopback bytes per connection per minute",
        "RSS, MB",
    ]
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for key in sorted(groups):
        sweep, _build, _runtime, config, ping = key
        if sweep != "idle":
            continue
        rows = groups[key]["after_heartbeat"]
        for n in sorted({m for m, _ in rows}):
            rs = [r for m, r in rows if m == n]
            window = rs[0]["window_secs"]
            cpu = [100 * r["cpu_ticks"] / CLK_TCK / window for r in rs]
            net = [r["lo_bytes"] / n / (window / 60) for r in rs]
            print(
                f"| `{config}` | {n} | {ping} | {window} "
                f"| {statistics.median(cpu):.2f} ({min(cpu):.2f}–{max(cpu):.2f}) "
                f"| {statistics.median(net):.0f} ({min(net):.0f}–{max(net):.0f}) "
                f"| {med_range_mb([r['rss_kb'] for r in rs])} |"
            )
    print()


def main():
    groups = load()
    print("### Main sweep (glibc, multi-thread runtime)\n")
    memory_table(groups, {"main"}, with_variant=False)
    print("### Build and runtime variants\n")
    memory_table(groups, {"main", "var"}, with_variant=True)
    print("### Idle CPU and heartbeat traffic\n")
    idle_table(groups)


if __name__ == "__main__":
    main()
