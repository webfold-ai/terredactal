#!/usr/bin/env python3
"""Microsoft Presidio runner — same contract as the other Track-A runners.

Presidio is pii-svc's documented breadth fallback. It runs a spaCy NER model
(en_core_web_lg) plus ~20 pattern recognizers (including Australian TFN/ABN/
Medicare and US identifiers) with context enhancement — so unlike the pure
regex tools it also returns contextual entities (PERSON / LOCATION / ORG).

It is therefore far heavier per call; the driver uses a low repeat count.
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
    repeats = int(sys.argv[2]) if len(sys.argv) > 2 else 1

    docs = [json.loads(l) for l in open(corpus_path) if l.strip()]
    corpus_bytes = sum(len(d["text"].encode()) for d in docs)

    t0 = time.perf_counter()
    from presidio_analyzer import AnalyzerEngine

    engine = AnalyzerEngine()
    engine.analyze("warmup x@y.com", language="en")  # force model load
    init_us = (time.perf_counter() - t0) * 1e6

    def detect(text: str):
        return engine.analyze(text=text, language="en")

    out = sys.stdout
    for d in docs:
        res = detect(d["text"])
        dets = [{"start": r.start, "end": r.end, "type": r.entity_type} for r in res]
        out.write(json.dumps({"id": d["id"], "dets": dets}) + "\n")
    out.flush()

    for d in docs:  # warmup
        detect(d["text"])

    t1 = time.perf_counter()
    found = 0
    for _ in range(repeats):
        for d in docs:
            found += len(detect(d["text"]))
    elapsed = time.perf_counter() - t1

    total_docs = len(docs) * repeats
    total_bytes = corpus_bytes * repeats
    stats = {
        "tool": "presidio",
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
