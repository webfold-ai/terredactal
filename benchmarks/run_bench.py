#!/usr/bin/env python3
"""Performance + resource driver.

Runs each tool's runner for several trials over the corpus, parses the one-line
JSON stats each runner prints to stderr, and reports the median of each metric
(throughput, per-doc latency, peak RSS, init/cold-start). Also captures runner
binary sizes. Writes results/perf.json and prints a markdown table.

Detections from the final trial double as the accuracy artifact in
results/detections/<tool>.jsonl (consumed by scorer.py).
"""

from __future__ import annotations

import json
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).parent
CORPUS = HERE / "corpus" / "corpus.jsonl"
RB = HERE / "runners" / "target" / "release"
DET = HERE / "results" / "detections"
def venv_py(name: str) -> str:
    p = Path(f"/tmp/bench-build/{name}/bin/python")
    return str(p) if p.exists() else sys.executable


DATAFOG_PY = venv_py("datafog-venv")
PRESIDIO_PY = venv_py("presidio-venv")

# (name, argv, repeats, trials). Python tools get fewer repeats (slower); MB/s is
# normalised by bytes processed, so figures stay comparable across repeat counts.
# Presidio (spaCy NER) is ~1000x heavier per call -> 1 repeat, fewer trials.
TOOLS = [
    ("pii-svc", [str(RB / "piisvc-runner")], 800, 5),
    ("worka", [str(RB / "worka-runner")], 800, 5),
    ("cloakrs", [str(RB / "cloakrs-runner")], 800, 5),
    ("datafog", [DATAFOG_PY, str(HERE / "runners" / "datafog_runner.py")], 60, 5),
]
if Path("/tmp/bench-build/presidio-venv/bin/python").exists():
    TOOLS.append(("presidio", [PRESIDIO_PY, str(HERE / "runners" / "presidio_runner.py")], 1, 3))
# GLiNER (NER; needs HuggingFace). Auto-included only if its venv exists.
if Path("/tmp/bench-build/gliner-venv/bin/python").exists():
    TOOLS.append(("gliner", [venv_py("gliner-venv"), str(HERE / "runners" / "gliner_runner.py")], 1, 3))

BINARIES = {
    "pii-svc": RB / "piisvc-runner",
    "worka": RB / "worka-runner",
    "cloakrs": RB / "cloakrs-runner",
}


def run_trial(argv, repeats, save_det: Path | None):
    proc = subprocess.run(
        argv + [str(CORPUS), str(repeats)],
        capture_output=True, text=True, check=True,
    )
    stats = json.loads(proc.stderr.strip().splitlines()[-1])
    if save_det is not None:
        save_det.write_text(proc.stdout)
    return stats


def main() -> None:
    if "--report-only" in sys.argv:  # re-print the table from a prior run
        print_table(json.loads((HERE / "results" / "perf.json").read_text()))
        return
    DET.mkdir(parents=True, exist_ok=True)
    perf = {}
    for name, argv, repeats, trials_n in TOOLS:
        print(f"benchmarking {name} ({trials_n} trials x {repeats} repeats)...", file=sys.stderr)
        trials = []
        for i in range(trials_n):
            # save detections only on the last trial
            save = DET / f"{name}.jsonl" if i == trials_n - 1 else None
            trials.append(run_trial(argv, repeats, save))
        agg = {
            "lang": trials[0]["lang"],
            "mb_per_s": round(statistics.median(t["mb_per_s"] for t in trials), 2),
            "docs_per_s": round(statistics.median(t["docs_per_s"] for t in trials), 0),
            "us_per_doc": round(statistics.median(t["us_per_doc"] for t in trials), 3),
            "us_per_doc_best": round(min(t["us_per_doc"] for t in trials), 3),
            "init_ms": round(statistics.median(t["init_us"] for t in trials) / 1000.0, 2),
            "peak_rss_mb": round(statistics.median(t["peak_rss_kb"] for t in trials) / 1024.0, 1),
            "repeats": repeats,
            "corpus_bytes": trials[0]["corpus_bytes"],
            "docs": trials[0]["docs"],
        }
        b = BINARIES.get(name)
        if b and b.exists():
            agg["binary_kb"] = round(b.stat().st_size / 1024.0, 0)
        perf[name] = agg

    (HERE / "results" / "perf.json").write_text(json.dumps(perf, indent=2))
    print_table(perf)


def print_table(perf: dict) -> None:
    # normalise relative speed to the fastest tool
    fastest = max(perf.values(), key=lambda v: v["mb_per_s"])["mb_per_s"]
    print("\n## Performance & resource usage (median of trials; Python tools fewer/slower)\n")
    print("| tool | lang | throughput (MB/s) | rel. speed | latency (µs/doc) | "
          "peak RSS (MB) | cold start (ms) | runner bin (KB) |")
    print("|---|---|---|---|---|---|---|---|")
    for name, a in perf.items():
        rel = f"{a['mb_per_s']/fastest:.3f}x" if a["mb_per_s"] else "  —  "
        binkb = f"{a['binary_kb']:.0f}" if "binary_kb" in a else "n/a (py)"
        print(f"| {name} | {a['lang']} | {a['mb_per_s']:.2f} | {rel} | {a['us_per_doc']:.2f} "
              f"| {a['peak_rss_mb']:.1f} | {a['init_ms']:.1f} | {binkb} |")


if __name__ == "__main__":
    main()
