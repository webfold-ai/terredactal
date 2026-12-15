#!/usr/bin/env python3
"""Summarises the timing runs in a raw/ directory into a markdown table.

    python3 perf.py results/raw > results/perf.md

Inputs (written by reproduce.sh):
  <key>.stats         STATS line from a throughput run (in-process sweeps; the median is taken here). Besides the
                      wall time of each sweep it carries the process CPU time of each sweep (`sweep_cpu_s`) and the
                      1-minute load average before and after, because the machine that produced a result is usually shared.
  <key>.time          WALL_S / MAXRSS_KB / CPU_S of the whole throughput process (includes writing findings)
  rss_<key>.err       the same from a dedicated run with one sweep and no findings output
                      (optional: when absent, the throughput run's peak RSS is used for both columns)
  first_<first_key>_N.err   WALL_S from cold-start runs (process spawn to FIRST_RESULT); median reported

The "subset" keys are timed on the first N documents (N = `docs` in the STATS line) so that every tool, including the
NER arms, is timed on the same text in the same session. docs/s is wall-clock; docs per CPU-second divides by the CPU time
the process used instead, which does not change when other processes take the cores. Where a tool uses several threads
the CPU figure is the total over threads.
"""

import glob
import json
import os
import re
import statistics
import sys

# (label, stats/time key, first-start key, optional)
TOOLS = [
    ("Presidio, shipped defaults (spaCy en_core_web_lg), subset", "presidio_default_subset", "sub_presidio_default", True),
    ("Presidio, defaults + AU (spaCy en_core_web_lg), subset", "presidio_au_subset", "sub_presidio_au", True),
    ("Presidio, AU + transformers NER (stanford-deidentifier-base), subset", "presidio_transformers_subset", "sub_presidio_transformers", True),
    ("Presidio, pattern recognizers only, subset", "presidio_patterns_subset", "sub_presidio_patterns", True),
    ("terredactal, NER on (patterns + GLiNER-PII), subset", "terredactal_ner_subset", "sub_terredactal_ner", True),
    ("terredactal, NER off (patterns only), subset", "terredactal_det_subset", "sub_terredactal_det", True),
    ("Presidio, shipped defaults, whole corpus", "presidio_default", "presidio_default", False),
    ("Presidio, defaults + AU, whole corpus", "presidio_au", "presidio_au", False),
    ("Presidio, pattern recognizers only, whole corpus", "presidio_patterns", "presidio_patterns", False),
    ("terredactal, NER off (patterns only), whole corpus", "terredactal_det", "terredactal_det", False),
    ("terredactal, resonance web only, whole corpus", "terredactal_resonance", "terredactal_resonance", True),
    ("terredactal, resonance web only, prose corpus = a public-domain novel, whole corpus", "terredactal_resonance_novel", "terredactal_resonance_novel", True),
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
    for label, key, first_key, optional in TOOLS:
        stats_path = os.path.join(raw, f"{key}.stats")
        if optional and not os.path.exists(stats_path):
            continue
        st = stats(stats_path)
        i = sorted(range(len(st["sweep_s"])), key=lambda k: st["sweep_s"][k])[len(st["sweep_s"]) // 2]
        sweep = st["sweep_s"][i]
        cpu = st.get("sweep_cpu_s") or []
        cpu_sweep = cpu[i] if len(cpu) == len(st["sweep_s"]) else None
        mb = st["bytes"] / 1e6
        _, rss_sweep_kb = err_fields(os.path.join(raw, f"{key}.time"))
        rss_path = os.path.join(raw, f"rss_{key}.err")
        rss_kb = err_fields(rss_path)[1] if os.path.exists(rss_path) else rss_sweep_kb
        # the numbered runs of this key only: first_<key>_<digit>.err, not another key that starts with it
        firsts = sorted(glob.glob(os.path.join(raw, f"first_{first_key}_[0-9].err")))
        first = statistics.median(err_fields(p)[0] for p in firsts) if firsts else float("nan")
        rows.append(
            dict(
                label=label,
                docs=st["docs"],
                dps=st["docs"] / sweep,
                cpu_dps=st["docs"] / cpu_sweep if cpu_sweep else float("nan"),
                mbps=mb / sweep,
                sweeps=len(st["sweep_s"]),
                rss=rss_kb / 1024,
                first=first,
                nfirst=len(firsts),
                init=st.get("init_s", st.get("import_and_init_s", float("nan"))),
                load=st.get("loadavg_before"),
            )
        )

    print("| tool | docs timed | docs/s (wall) | docs per CPU-second | MB/s (UTF-8, wall) | sweeps | peak RSS MB | cold start s (median) | model load / init s | load avg before |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for r in rows:
        load = f"{r['load']:.1f}" if r["load"] is not None else "-"
        print(
            f"| {r['label']} | {r['docs']:,} | {r['dps']:,.1f} | {r['cpu_dps']:,.1f} | {r['mbps']:.3f} | {r['sweeps']} | "
            f"{r['rss']:,.0f} | {r['first']:.3f} ({r['nfirst']} runs) | {r['init']:.1f} | {load} |"
        )


if __name__ == "__main__":
    main()
