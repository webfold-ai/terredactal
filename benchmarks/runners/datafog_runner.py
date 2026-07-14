#!/usr/bin/env python3
"""DataFog runner — same contract as the Rust runners (bench-harness).

  argv[1] = corpus.jsonl   argv[2] = repeats (default 100)
  stdout  = detections JSONL   {"id":N,"dets":[{"start":S,"end":E,"type":"RAW"}]}
  stderr  = one JSON line of timing/resource stats.

Uses DataFog's core regex engine (`datafog.scan`, engine="regex") — the tier
that installs without optional ML deps, matching the deterministic comparison.
"""

from __future__ import annotations

import json
import sys
import time


def peak_rss_kb() -> int:
    try:
        with open("/proc/self/status") as fh:
            for line in fh:
                if line.startswith("VmHWM:"):
                    return int(line.split()[1])
    except OSError:
        pass
    return 0


def main() -> None:
    corpus_path = sys.argv[1]
    repeats = int(sys.argv[2]) if len(sys.argv) > 2 else 100

    docs = []
    with open(corpus_path) as fh:
        for line in fh:
            line = line.strip()
            if line:
                docs.append(json.loads(line))
    corpus_bytes = sum(len(d["text"].encode()) for d in docs)

    # init: importing datafog + first scan compiles the regex annotator lazily.
    t0 = time.perf_counter()
    import datafog

    datafog.scan("warmup x@y.com", engine="regex")
    init_us = (time.perf_counter() - t0) * 1e6

    def detect(text: str):
        return datafog.scan(text, engine="regex").entities

    # one pass for the accuracy artifact
    out = sys.stdout
    for d in docs:
        ents = detect(d["text"])
        dets = [{"start": e.start, "end": e.end, "type": e.type} for e in ents]
        out.write(json.dumps({"id": d["id"], "dets": dets}) + "\n")
    out.flush()

    # warmup
    for d in docs:
        detect(d["text"])

    # timed passes
    t1 = time.perf_counter()
    found = 0
    for _ in range(repeats):
        for d in docs:
            found += len(detect(d["text"]))
    elapsed = time.perf_counter() - t1

    total_docs = len(docs) * repeats
    total_bytes = corpus_bytes * repeats
    stats = {
        "tool": "datafog",
        "lang": "python",
        "docs": len(docs),
        "corpus_bytes": corpus_bytes,
        "repeats": repeats,
        "elapsed_s": round(elapsed, 6),
        "docs_per_s": round(total_docs / elapsed, 1),
        "mb_per_s": round((total_bytes / 1_048_576) / elapsed, 2),
        "us_per_doc": round(elapsed * 1e6 / total_docs, 3),
        "init_us": round(init_us, 1),
        "peak_rss_kb": peak_rss_kb(),
        "checksum_found": found,
    }
    sys.stderr.write(json.dumps(stats) + "\n")


if __name__ == "__main__":
    main()
