#!/usr/bin/env python3
"""Turns results/sizes.json and results/raw/*.jsonl into the Markdown tables
in docs/spikes/wasm-core.md. Usage: python3 analyze.py"""
import glob
import json
import statistics
from collections import defaultdict

CONFIGS = ["chromium", "chromium-4x", "firefox", "webkit"]
VARIANTS = ["ts", "json-z", "json-3", "swb-z"]
NAMES = {
    "ts": "TypeScript",
    "json-z": "WASM, JSON out, size-optimised",
    "json-3": "WASM, JSON out, speed-optimised",
    "swb-z": "WASM, JS objects out (serde-wasm-bindgen)",
}


def med(xs):
    return statistics.median(xs) if xs else float("nan")


def load(name):
    try:
        return [json.loads(l) for l in open(f"results/raw/{name}.jsonl")]
    except FileNotFoundError:
        return []


def kb(n):
    return f"{n / 1000:.1f}"


def sizes():
    print("### Size (bytes in thousands; brotli -q 11, gzip -9)\n")
    print("| Build | WASM raw | WASM gzip | WASM brotli | JS glue brotli | Total brotli |")
    print("|---|---|---|---|---|---|")
    for s in json.load(open("results/sizes.json")):
        if "wasm" in s:
            w, j = s["wasm"], s["js"]
            print(f"| {s['variant']} | {kb(w['raw'])} | {kb(w['gzip'])} | {kb(w['brotli'])} | {kb(j['brotli'])} | {kb(w['brotli'] + j['brotli'])} |")
        else:
            j = s["js"]
            print(f"| {s['variant']} (minified JS) | | | | {kb(j['brotli'])} | {kb(j['brotli'])} |")
    print()


def startup(rows_by_cfg):
    print("### Start-up: time to a usable core, ms (median of 8 launches; warm = median of 40 loads)\n")
    print("| Browser | Core | Cold: import | Cold: instantiate | Cold: first sync | Cold: first view | Cold: ready | Cold: ready max | Warm: instantiate | Warm: ready |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for cfg in CONFIGS:
        rows = rows_by_cfg.get(cfg, [])
        for v in VARIANTS:
            cold = [r["startup"] for r in rows if r["variant"] == v and r["kind"] == "cold" and "startup" in r]
            warm = [r["startup"] for r in rows if r["variant"] == v and r["kind"] == "warm" and "startup" in r]
            if not cold:
                continue
            f = lambda xs, k: f"{med([x[k] for x in xs]):.1f}"
            print(
                f"| {cfg} | {v} | {f(cold, 'import_ms')} | {f(cold, 'instantiate_ms')} | {f(cold, 'first_sync_ms')} | "
                f"{f(cold, 'first_view_ms')} | {f(cold, 'core_ready_ms')} | {max(x['core_ready_ms'] for x in cold):.1f} | "
                f"{f(warm, 'instantiate_ms')} | {f(warm, 'core_ready_ms')} |"
            )
    print()


def steady(rows_by_cfg):
    print("### Steady state, ms per operation (median of per-launch medians; range of those medians)\n")
    print("| Browser | Core | Sync frame, 2,500 messages | Frame of 100 messages | View of 100 messages | One live message + view |")
    print("|---|---|---|---|---|---|")
    ratios = defaultdict(dict)
    for cfg in CONFIGS:
        rows = rows_by_cfg.get(cfg, [])
        for v in VARIANTS:
            full = [r["full"] for r in rows if r["variant"] == v and r["kind"] == "full" and "full" in r]
            if not full:
                continue
            cells = []
            for k in ["sync_2500", "batch_100", "view_100", "live_1_plus_view"]:
                ms = [x[k]["median"] for x in full]
                ratios[(cfg, k)][v] = med(ms)
                prec = 2 if med(ms) >= 1 else 3
                cells.append(f"{med(ms):.{prec}f} ({min(ms):.{prec}f}–{max(ms):.{prec}f})")
            print(f"| {cfg} | {v} | " + " | ".join(cells) + " |")
    print()
    print("### WASM time as a multiple of TypeScript (medians)\n")
    print("| Browser | Operation | json-z | json-3 | swb-z |")
    print("|---|---|---|---|---|")
    for (cfg, k), d in ratios.items():
        if "ts" in d:
            print(f"| {cfg} | {k} | " + " | ".join(f"{d[v] / d['ts']:.1f}×" if v in d else "" for v in ["json-z", "json-3", "swb-z"]) + " |")
    print()


def memory():
    rows = load("memory")
    if not rows:
        return
    print("### Memory after the sync frame and 2,000 live messages (Chromium, 4,500 messages held)\n")
    print("| Core | JS heap growth, MiB | WASM linear memory growth, MiB | Total, MiB |")
    print("|---|---|---|---|")
    for v in ["ts", "json-z", "swb-z"]:
        ms = [r["memory"] for r in rows if r["variant"] == v and "memory" in r]
        if not ms:
            continue
        js = med([(m["js_heap_after"] - m["js_heap_before"]) / 2**20 for m in ms])
        wa = med([((m["wasm_after"] or 0) - (m["wasm_before"] or 0)) / 2**20 for m in ms])
        print(f"| {v} | {js:.2f} | {wa:.2f} | {js + wa:.2f} |")
    print()


def csp():
    rows = load("csp-b")
    if not rows:
        return
    print("### Strict policy without 'wasm-unsafe-eval'\n")
    print("| Browser | Core | Result | Violation event |")
    print("|---|---|---|---|")
    for r in rows:
        res = "runs" if "error" not in r else "blocked: " + r["error"].split("\n")[0][:90].replace("|", "\\|")
        viol = ", ".join(sorted({x["directive"] for x in r.get("violations", [])})) or "none"
        print(f"| {r['config']} | {r['variant']} | {res} | {viol} |")
    print()


def checks(rows_by_cfg):
    digests = set()
    errors = 0
    violations = 0
    isolated = set()
    loads = 0
    uas = {}
    for cfg, rows in rows_by_cfg.items():
        for r in rows:
            loads += 1
            if "error" in r:
                errors += 1
            errors += len(r.get("page_errors", []))
            violations += len(r.get("violations", []))
            if "digest" in r:
                digests.add(r["digest"])
            isolated.add(r.get("isolated"))
            uas[cfg] = r.get("ua")
    print("### Checks\n")
    print(f"- Page loads: {loads}; errors: {errors}; CSP/Trusted Types violations: {violations}")
    print(f"- Distinct final-state digests across all full runs: {len(digests)} {sorted(d[:16] for d in digests)}")
    print(f"- crossOriginIsolated values seen: {sorted(map(str, isolated))}")
    for cfg, ua in uas.items():
        print(f"- {cfg}: {ua}")
    print()


def main():
    rows_by_cfg = {c: load(c) for c in CONFIGS}
    sizes()
    startup(rows_by_cfg)
    steady(rows_by_cfg)
    memory()
    csp()
    checks(rows_by_cfg)


if __name__ == "__main__":
    main()
