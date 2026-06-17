#!/usr/bin/env python3
"""GLiNER runner — same contract as the other Track-A runners.

GLiNER is the zero-shot NER model family that **pii-svc itself integrates** for
its contextual pass (via gline-rs/ONNX). This runner exercises the Python
`gliner` library directly, as a standalone point of comparison.

It requires a model download from the HuggingFace Hub, so it only runs where HF
egress is permitted (or the model is pre-mounted into the HF cache). Set
`PII_GLINER_MODEL` to override the model id.

    pip install gliner torch
    PII_GLINER_MODEL=knowledgator/gliner-pii-base-v1.0 python gliner_runner.py corpus.jsonl 1
"""

from __future__ import annotations

import json
import os
import sys
import time

# Label set aligned with the corpus families (and pii-svc's default PII labels).
LABELS = [
    "person name", "street address", "organization", "email", "phone number",
    "credit card number", "ip address", "social security number",
    "passport number", "driver license number", "bank account number",
    "date of birth", "api key", "username", "password",
]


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
    model_id = os.environ.get("PII_GLINER_MODEL", "knowledgator/gliner-pii-base-v1.0")

    docs = [json.loads(l) for l in open(corpus_path) if l.strip()]
    corpus_bytes = sum(len(d["text"].encode()) for d in docs)

    t0 = time.perf_counter()
    from gliner import GLiNER

    model = GLiNER.from_pretrained(model_id)
    model.predict_entities("warmup", LABELS)
    init_us = (time.perf_counter() - t0) * 1e6

    def detect(text: str):
        return model.predict_entities(text, LABELS, threshold=0.5)

    out = sys.stdout
    for d in docs:
        ents = detect(d["text"])
        dets = [{"start": e["start"], "end": e["end"], "type": e["label"]} for e in ents]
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
        "tool": "gliner", "lang": "python", "model": model_id,
        "docs": len(docs), "corpus_bytes": corpus_bytes, "repeats": repeats,
        "elapsed_s": round(elapsed, 6),
        "docs_per_s": round(total_docs / elapsed, 1),
        "mb_per_s": round((total_bytes / 1_048_576) / elapsed, 2),
        "us_per_doc": round(elapsed * 1e6 / total_docs, 3),
        "init_us": round(init_us, 1), "peak_rss_kb": peak_rss_kb(),
        "checksum_found": found,
    }
    sys.stderr.write(json.dumps(stats) + "\n")


if __name__ == "__main__":
    main()
