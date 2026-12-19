#!/usr/bin/env python3
"""Turns results/raw/*.jsonl into the Markdown tables in docs/spikes/encrypted-sqlite.md.

Each cell is the median over the runs of that cell. Latencies are in
milliseconds unless the column says otherwise. "CPU over no key" compares a
cipher with the same library opened without a key.
"""
import json
import os
import statistics
from collections import defaultdict

RAW = os.path.join(os.path.dirname(os.path.abspath(__file__)), "results", "raw")
CONFIGS = [
    (("stock", "none"), "Stock SQLite, plain"),
    (("mc", "none"), "Multiple Ciphers, no key"),
    (("mc", "chacha20"), "ChaCha20-Poly1305"),
    (("mc", "aegis"), "AEGIS-256"),
]
CIPHERS = {"none": "Plain", "chacha20": "ChaCha20-Poly1305", "aegis": "AEGIS-256"}


def load(name):
    path = os.path.join(RAW, name)
    if not os.path.exists(path):
        return []
    return [json.loads(line) for line in open(path)]


def ms(us):
    v = us / 1000
    return f"{v:.3f}" if v < 1 else f"{v:.2f}" if v < 10 else f"{v:.1f}" if v < 100 else f"{v:,.0f}"


def mib(b):
    return f"{b / 2**20:,.1f}" if b < 100 * 2**20 else f"{b / 2**20:,.0f}"


def med(rows, key):
    return statistics.median(r[key] for r in rows)


def config(d):
    return (d["label"].split("|")[0], d["cipher"])


def table(header, rows):
    print("| " + " | ".join(header) + " |")
    print("|" + "---|" * len(header))
    for r in rows:
        print("| " + " | ".join(str(c) for c in r) + " |")
    print()


def build():
    rows = load("build.jsonl")
    if not rows:
        return
    print("## Build\n")
    libs = {r["variant"]: r for r in rows if r["cmd"] == "cbuild"}
    bins = {r["variant"]: r["bytes"] for r in rows if r["cmd"] == "binary"}
    names = {
        "stock": "rusqlite bundled SQLite (no encryption)",
        "all": "Multiple Ciphers, all eight ciphers",
        "two": "Multiple Ciphers, ChaCha20 + AEGIS + AES-256-GCM",
    }
    out = []
    for v, name in names.items():
        lib = libs.get(v, {})
        out.append([
            name,
            f"{lib['seconds']} s" if lib else "(inside cargo)",
            mib(lib["lib_bytes"]) if lib else "",
            f"{bins[v] / 2**20:.2f}",
            f"+{(bins[v] - bins['stock']) / 2**20:.2f}" if v != "stock" else "",
        ])
    table(["Build", "C compile", "libsqlite3.a, MiB", "Stripped binary, MiB", "Over stock, MiB"], out)
    only = libs.get("chacha20 only")
    if only:
        print(f"ChaCha20 as the only cipher: {only['result']}.\n")


def sweep(name):
    rows = load(name)
    if not rows:
        return
    env = next((r for r in rows if r["cmd"] == "env"), None)
    runs = max(int(r["label"].split("|")[1]) for r in rows if "|" in r.get("label", ""))
    print(f"## {name.removesuffix('.jsonl')}\n")
    if env:
        print(f"{env['messages']:,} messages seeded, on {env['fs']}; {runs} runs per cell.\n")
    libs = sorted({r["lib"] for r in rows if "lib" in r})
    print("Libraries: " + "; ".join(libs) + ".\n")

    seeds = [r for r in rows if r["cmd"] == "seed"]
    if seeds:
        print("### Seeding (bulk insert, journal off)\n")
        base = next((r for r in seeds if r["cipher"] == "none"), None)
        table(
            ["Database", "Wall, s", "CPU, s", "CPU over plain", "File, MiB", "Pages", "File over plain"],
            [[
                CIPHERS[r["cipher"]], r["wall_s"], r["cpu_s"],
                f"{(r['cpu_s'] / base['cpu_s'] - 1) * 100:+.0f} %" if base and r is not base else "",
                mib(r["db_bytes"]), f"{r['pages']:,}",
                f"{(r['db_bytes'] / base['db_bytes'] - 1) * 100:+.1f} %" if base and r is not base else "",
            ] for r in seeds],
        )

    by = defaultdict(list)
    for r in rows:
        if r["cmd"] in ("open", "history", "search", "write"):
            by[r["cmd"]].append(r)

    out = []
    for key, name_ in CONFIGS:
        rs = [r for r in by["open"] if config(r) == key]
        if rs:
            out.append([name_, len(rs), ms(med(rs, "ready_us")), ms(max(r["ready_us"] for r in rs)),
                        ms(med(rs, "first_page_us")), f"{med(rs, 'peak_rss_kib') / 1024:.1f}"])
    if out:
        print("### Start-up (process start to channel list read; then first history page)\n")
        table(["Configuration", "Starts", "Ready p50", "Ready max", "First page p50", "Peak RSS, MiB"], out)

    print("### History page of 50 messages\n")
    for mode, title in [
        ("uniform", "Any page of any channel, first pass"),
        ("uniform|again", "Same pages again, new connection (file in the OS cache)"),
        ("recent", "Newest page, busy channels more often"),
    ]:
        out = []
        base = None
        for key, name_ in CONFIGS:
            rs = [r for r in by["history"] if config(r) == key
                  and r["mode"] + ("|again" if r["label"].endswith("|again") else "") == mode]
            if not rs:
                continue
            cpu = med(rs, "cpu_us")
            base = cpu if key == ("mc", "none") else base
            out.append([name_, ms(med(rs, "p50_us")), ms(med(rs, "p99_us")), ms(max(r["max_us"] for r in rs)),
                        f"{cpu:.0f}", f"{(cpu / base - 1) * 100:+.0f} %" if base and key[1] != "none" else ""])
        if out:
            print(f"{title}:\n")
            table(["Configuration", "p50", "p99", "Max", "CPU per query, µs", "CPU over no key"], out)

    print("### Full-text search\n")
    kinds = []
    for r in by["search"]:
        if r["kind"] not in kinds:
            kinds.append(r["kind"])
    for kind in kinds:
        out = []
        base = None
        for key, name_ in CONFIGS:
            rs = [r for r in by["search"] if config(r) == key and r["kind"] == kind]
            if not rs:
                continue
            cpu = med(rs, "cpu_us")
            base = cpu if key == ("mc", "none") else base
            out.append([name_, ms(med(rs, "p50_us")), ms(med(rs, "p95_us")), ms(max(r["max_us"] for r in rs)),
                        ms(cpu), f"{(cpu / base - 1) * 100:+.0f} %" if base and key[1] != "none" else ""])
        print(f"{kind.capitalize()}:\n")
        table(["Configuration", "p50", "p95", "Max", "CPU per query", "CPU over no key"], out)

    print("### Write transaction (one message: counter, row, full-text index, commit)\n")
    for sync in ("normal", "full"):
        for load_ in ("200", "flood"):
            out = []
            base = None
            for key, name_ in CONFIGS:
                rs = [r for r in by["write"] if config(r) == key and r["sync"] == sync and r["load"] == load_]
                if not rs:
                    continue
                cpu = med(rs, "cpu_us")
                base = cpu if key == ("mc", "none") else base
                out.append([name_, f"{med(rs, 'per_s'):,.0f}", ms(med(rs, "p50_us")), ms(med(rs, "p99_us")),
                            ms(med(rs, "p999_us")), f"{cpu:.0f}", f"{(cpu / base - 1) * 100:+.0f} %" if base and key[1] != "none" else ""])
            title = "flood" if load_ == "flood" else f"{load_} per second"
            if not out:
                continue
            print(f"synchronous={sync.upper()}, {title}:\n")
            table(["Configuration", "Achieved per s", "p50", "p99", "p99.9", "CPU per txn, µs", "CPU over no key"], out)


def backups(name):
    rows = load(name)
    if not rows:
        return
    print(f"## {name.removesuffix('.jsonl')}\n")
    out = []
    for r in rows:
        if r["cmd"] in ("backup", "vacuum"):
            out.append([r["label"], CIPHERS[r["cipher"]], r["wall_s"], r["cpu_s"], mib(r["src_bytes"]),
                        mib(r["dst_bytes"]), f"{r['peak_rss_kib'] / 1024:.0f}"])
    table(["Method", "Database", "Wall, s", "CPU, s", "Source, MiB", "Copy, MiB", "Peak RSS, MiB"], out)
    table(
        ["Copy", "Database", "Opens with the key", "With another key", "Without a key"],
        [[r["label"], CIPHERS[r["cipher"]], r["with_key"], r["with_key_b"], r["without_key"]]
         for r in rows if r["cmd"] == "verify"],
    )
    table(
        ["Rekey", "From", "To", "In WAL mode", "Wall, s", "CPU, s", "File after, MiB", "Peak RSS, MiB"],
        [[r["label"], CIPHERS[r["cipher"]], CIPHERS[r["to"]], r["first_try"], r["wall_s"], r["cpu_s"],
          mib(r["db_bytes"]), f"{r['peak_rss_kib'] / 1024:.0f}"] for r in rows if r["cmd"] == "rekey"],
    )


def props():
    rows = load("props.jsonl")
    if not rows:
        return
    print("## props\n")
    names = []
    values = defaultdict(dict)
    for r in rows:
        if r["cmd"] == "prop":
            if r["prop"] not in names:
                names.append(r["prop"])
            values[r["prop"]][r["cipher"]] = r["value"]
    table(
        ["Fact"] + list(CIPHERS.values()),
        [[n.strip()] + [values[n].get(c, "") for c in CIPHERS] for n in names],
    )
    table(
        ["Key given as", "Cipher", "Open and first read p50", "Max", "Peak RSS, MiB"],
        [[r["keymode"], CIPHERS[r["cipher"]], ms(r["p50_us"]), ms(r["max_us"]), f"{r['peak_rss_kib'] / 1024:.1f}"]
         for r in rows if r["cmd"] == "kdf"],
    )


if __name__ == "__main__":
    build()
    for f in sorted(os.listdir(RAW)):
        if f.startswith(("main", "smoke.", "order-check")):
            sweep(f)
    for f in sorted(os.listdir(RAW)):
        if "backup" in f:
            backups(f)
    props()
