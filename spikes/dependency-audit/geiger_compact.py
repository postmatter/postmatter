#!/usr/bin/env python3
"""Reduces `cargo geiger --output-format Json` on stdin to one compact JSON
object for the variant in argv[1]: per crate, the used and unused unsafe
counts and whether it forbids unsafe code."""
import json
import sys

d = json.load(sys.stdin)
pk = []
for p in d["packages"]:
    i, u = p["package"]["id"], p["unsafety"]
    pk.append({"package": {"id": {"name": i["name"], "version": i["version"]}},
               "unsafety": {"used": u["used"], "forbids_unsafe": u["forbids_unsafe"],
                            "unused_unsafe": sum(x["unsafe_"] for x in u["unused"].values())}})
print(json.dumps({"cmd": "geiger", "variant": sys.argv[1], "packages": pk,
                  "used_but_not_scanned_files": d["used_but_not_scanned_files"],
                  "packages_without_metrics": d["packages_without_metrics"]}))
