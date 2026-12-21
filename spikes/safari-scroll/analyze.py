#!/usr/bin/env python3
"""Turns results/raw/<client>.json into results/tables.md. Usage: analyze.py"""
import json, statistics
from pathlib import Path

CLIENTS = [c for c in ["chromium", "firefox", "webkit", "safari", "ios-safari"] if Path(f"results/raw/{c}.json").exists()]
STRATS = ["native", "js-height", "js-anchor", "reverse"]
D = {c: json.load(open(f"results/raw/{c}.json")) for c in CLIENTS}


def table(head, rows):
    return "\n".join(["| " + " | ".join(head) + " |", "|" + "---|" * len(head)] + ["| " + " | ".join(map(str, r)) + " |" for r in rows])


def cell(c, strat, scen, cv, key):
    xs = [r[key] for r in D[c]["results"] if r["strategy"] == strat and r["scenario"] == scen and r["cv"] == cv and key in r]
    if not xs:
        return ""
    lo, hi = min(xs), max(xs)
    f = lambda v: f"{v:g}"
    return f(statistics.median(xs)) if lo == hi else f"{f(statistics.median(xs))} ({f(lo)}–{f(hi)})"


print("Browsers: " + ", ".join(f"{c} {D[c].get('ua', '')}" for c in CLIENTS) + "\n")
print(table(["Feature"] + CLIENTS, [[k] + [str(D[c]["supports"][k]) for c in CLIENTS] for k in D[CLIENTS[0]]["supports"]]))
SC = [("prepend-mid", False, "drift_frame", "Prepend 50 older, reading mid-list: drift px"),
      ("prepend-top", False, "drift_frame", "Prepend 50 older at scrollTop 0: drift px"),
      ("new-at-bottom", False, "gap_px", "New message while at bottom: gap from bottom px"),
      ("new-scrolled-up", False, "drift_frame", "New message while scrolled up: drift px"),
      ("grow-above", False, "drift_sync", "Row above grows 150 px: drift px, same task"),
      ("grow-above", False, "drift_frame", "Row above grows 150 px: drift px, after 2 frames"),
      ("scroll-up", False, "error_max_px", "Scroll up 25 × 300 px (200 rows): worst jump px"),
      ("scroll-up", True, "error_max_px", "Same, 1,000 rows with content-visibility: worst jump px"),
      ("scroll-up", True, "error_sum_px", "Same, 1,000 rows with content-visibility: summed jumps px")]
for title, ok in [("", True)]:
    pass
for scen, cv, key, name in SC:
    print(f"\n## {name}\n")
    print(table(["Strategy"] + CLIENTS, [[s] + [cell(c, s, scen, cv, key) for c in CLIENTS] for s in STRATS]))
print("\n## Render 2,000 rows (native): layout ms / first frame ms / append one ms\n")
rows = []
for cv in (False, True):
    rows.append(["content-visibility" if cv else "plain"] + [" / ".join(cell(c, "native", "render-2000", cv, k) for k in ("layout_ms", "first_frame_ms", "append_one_ms")) for c in CLIENTS])
print(table(["List"] + CLIENTS, rows))
