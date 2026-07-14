# pii-svc benchmarks

A reproducible, apples-to-apples comparison of `pii-svc` against other
open-source PII detectors and secret scanners, on a synthetic, **checksum-valid,
labelled** corpus. Two tracks:

* **Track A — PII detection (in-process libraries):**
  `pii-svc` (pii-core) vs [worka-ai/pii] vs [cloakrs] vs [DataFog] vs
  [Microsoft Presidio]. Measures throughput, per-document latency, peak RSS,
  cold start, and span-level precision/recall/F1.
* **Track B — secret scanning (CLI over a directory):**
  `pii-svc scan` vs [trufflehog] vs [rusty-hog] (`duroc_hog`). Measures scan
  wall-time, steady-state throughput, peak RSS, and credential recall/precision.

See [`../BENCHMARKS.md`](../BENCHMARKS.md) for the methodology write-up and the
results, including the important caveats.

## Why these numbers are fair (and where they aren't)

* The corpus is **ASCII-only**, so a Rust byte offset equals a Python character
  offset — the cross-language comparison is exact.
* Identifiers are **checksum-valid** (Luhn, AU TFN/ABN/Medicare, IBAN mod-97,
  US-SSN ranges), and every document carries **distractors** (invalid-Luhn
  cards, out-of-range SSNs, malformed IPs, version strings) so precision is
  measured, not assumed.
* Each tool is run through its **native, in-process API** (Track A) or its
  **native CLI** (Track B) — no HTTP round-trips bias the library numbers.
* Type vocabularies are normalised to a common family schema in `scorer.py`
  (e.g. credential sub-types collapse into one `CREDENTIAL` family so a tool
  that labels an AWS key `API_KEY` still gets credit). The mapping is auditable.

## Layout

```
corpus/gen_corpus.py      seeded corpus generator -> corpus.jsonl + gold.jsonl
runners/                  one runner per tool, uniform I/O contract:
  Cargo.toml                standalone workspace (detached from the parent)
  harness/                  shared Rust driver (timing + peak RSS)
  piisvc/ worka/ cloakrs/   Rust runners (competitors pinned by git rev)
  datafog_runner.py         DataFog (regex engine)
  presidio_runner.py        Presidio (spaCy NER + recognizers)
  gliner_runner.py          GLiNER (needs HuggingFace; see caveats)
run_bench.py              Track A: perf medians + detections
scorer.py                 Track A: precision/recall/F1 -> results/accuracy*.{json,md}
scan_bench.py             Track B: secret-scanner perf + credential recall/precision
results/                  committed: *.json summaries + *.md tables
```

## Reproduce

Prereqs: a Rust toolchain, Python 3.11+, Go (for trufflehog), and a C toolchain
(for rusty-hog's libgit2). Network access to crates.io, pypi, and github.

```bash
cd benchmarks

# 1. corpus (seeded; same seed => identical corpus)
python3 corpus/gen_corpus.py --n 600

# 2. Track A — build runners (pii-core local; competitors via pinned git revs)
( cd runners && cargo build --release )
python3 -m venv .venv-datafog  && .venv-datafog/bin/pip install datafog
python3 -m venv .venv-presidio && .venv-presidio/bin/pip install presidio-analyzer \
   && .venv-presidio/bin/python -m spacy download en_core_web_lg
python3 run_bench.py            # perf + detections
python3 scorer.py               # accuracy tables

# 3. Track B — build the scanners, then run
( cd /path/to/trufflehog && go build -o trufflehog . )
( cd /path/to/rusty-hog  && cargo build --release --bin duroc_hog )
python3 scan_bench.py
```

The Python runner paths in `run_bench.py` / `scan_bench.py` point at the
benchmarking VM's venvs and built binaries; adjust the constants at the top of
each file for your environment.

## The NER tier (GLiNER + pii-svc's own NER) — HuggingFace required

`pii-svc`'s contextual pass and a standalone GLiNER comparison both download a
model from the HuggingFace Hub. Where HF egress is blocked (as in a locked-down
sovereign environment) the model can't be fetched and these are skipped —
pii-svc itself is **fail-soft** here and runs on its deterministic passes.
`gliner_runner.py` and a full-NER `pii-svc` build slot into the same harness
unchanged once HF (`huggingface.co` + `cdn-lfs.huggingface.co`) is reachable or
the model is pre-mounted into the cache.

[worka-ai/pii]: https://github.com/worka-ai/pii
[cloakrs]: https://github.com/kadir/cloakrs
[DataFog]: https://github.com/DataFog/datafog-python
[Microsoft Presidio]: https://github.com/microsoft/presidio
[trufflehog]: https://github.com/trufflesecurity/trufflehog
[rusty-hog]: https://github.com/newrelic/rusty-hog
