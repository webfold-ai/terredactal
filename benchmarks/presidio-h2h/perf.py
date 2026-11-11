#!/usr/bin/env python3
"""Summarises the raw timing files in results/raw/ into a markdown table.

    python3 perf.py results/raw > results/perf.md

Inputs (written by the commands in README.md):
  <tool>.stats        STATS line from the throughput run (in-process sweeps, median taken here)
  <tool>.time         WALL_S / MAXRSS_KB from the throughput run (includes writing findings)
  rss_<tool>.err      WALL_S / MAXRSS_KB from a dedicated run with one sweep and no findings output
  first_<tool>.err    WALL_S from five cold-start runs (process spawn to FIRST_RESULT); median reported
"""

import glob
import json
import os
import re
import statistics
import sys

TOOLS = [
    ("Presidio, shipped defaults", "presidio_default"),
    ("Presidio, defaults + AU recognizers", "presidio_au"),
    ("Presidio, pattern recognizers only", "presidio_patterns"),
    ("terredactal, det arm (no NER)", "terredactal_det"),
]


def stats(path):
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.startswith("STATS "):
                return json.loads(line[len("STATS "):])
    raise SystemExit(f"no STATS line in {path}")


def err_fields(path):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    m = re.search(r"WALL_S ([\d.]+) MAXRSS_KB (\d+)", text)
    if not m:
        raise SystemExit(f"no WALL_S line in {path}")
    return float(m.group(1)), int(m.group(2))


def main():
    raw = sys.argv[1]
    rows = []
    for label, key in TOOLS:
        st = stats(os.path.join(raw, f"{key}.stats"))
        sweep = statistics.median(st["sweep_s"])
        mb = st["bytes"] / 1e6
        _, rss_sweep_kb = err_fields(os.path.join(raw, f"{key}.time"))
        _, rss_kb = err_fields(os.path.join(raw, f"rss_{key}.err"))
        firsts = sorted(glob.glob(os.path.join(raw, f"first_{key}_*.err")))
        first = statistics.median(err_fields(p)[0] for p in firsts)
        rows.append(
            (
                label,
                st["docs"] / sweep,
                mb / sweep,
                len(st["sweep_s"]),
                sweep,
                rss_kb / 1024,
                rss_sweep_kb / 1024,
                first,
                len(firsts),
            )
        )

    print("| tool | docs/s | MB/s (UTF-8) | sweeps | median sweep s | peak RSS MB (1 sweep, no output) | peak RSS MB (throughput run) | cold start s (median) | cold-start runs |")
    print("|---|---|---|---|---|---|---|---|---|")
    for r in rows:
        print(f"| {r[0]} | {r[1]:,.0f} | {r[2]:.2f} | {r[3]} | {r[4]:.3f} | {r[5]:,.0f} | {r[6]:,.0f} | {r[7]:.3f} | {r[8]} |")


if __name__ == "__main__":
    main()
