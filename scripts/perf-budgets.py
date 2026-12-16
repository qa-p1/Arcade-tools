#!/usr/bin/env python3
"""Copy Link's budgets.json with Tools' own raised limits (DECISIONS D46).

Usage: perf-budgets.py LINK_BUDGETS OUT
"""
import json
import sys

# Each raise needs a decision in docs/v1/DECISIONS.md; these stay ratchets.
OVERRIDES = {("xvfb", "perf", "tools", "disk_mb"): 405}  # D46


def apply(budgets: dict) -> dict:
    for path, value in OVERRIDES.items():
        node = budgets
        for key in path[:-1]:
            node = node[key]
        if path[-1] not in node:
            raise SystemExit(f"budget {'.'.join(path)} missing in Link's budgets.json")
        if node[path[-1]] >= value:
            raise SystemExit(f"Link's {'.'.join(path)} is already {node[path[-1]]}; drop the override")
        node[path[-1]] = value
    return budgets


def main() -> None:
    src, out = sys.argv[1:3]
    with open(src, encoding="utf-8") as f:
        budgets = apply(json.load(f))
    with open(out, "w", encoding="utf-8") as f:
        json.dump(budgets, f, indent=2)


if __name__ == "__main__":
    main()
