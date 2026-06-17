<!-- Numbers come from benchmarks/results/*.json — see benchmarks/README.md to reproduce. -->
# pii-svc benchmarks — speed, accuracy, and resource usage vs the field

`pii-svc` compared against five other open-source tools on a synthetic,
**checksum-valid, labelled** corpus (600 documents, ASCII, seed `20260617`),
across two tracks:

* **Track A — PII detection (in-process libraries):** `pii-svc` (its `pii-core`
  engine) vs **worka-ai/pii**, **cloakrs**, **DataFog**, and **Microsoft
  Presidio**.
* **Track B — secret scanning (CLI over a directory):** `pii-svc scan` vs
  **trufflehog** and **rusty-hog** (`duroc_hog`).

Everything is reproducible from [`benchmarks/`](benchmarks/) (seeded corpus,
pinned competitor revisions, runner sources). This is an honest engineering
comparison: favourable to `pii-svc` on some axes (speed, footprint, precision,
Australian + credential coverage, secret scanning) and unfavourable on others
(recall breadth, US-locale, contextual NER) — and it says so plainly.

> ⚠️ **The neural NER tier is not measured here.** `pii-svc`'s contextual pass
> (GLiNER via gline-rs), a standalone GLiNER comparison, and DataFog's GLiNER
> mode all need a HuggingFace model download, which is **blocked by this
> environment's network egress policy** (`huggingface.co` not in the allowlist).
> The figures below are the **deterministic + spaCy** tier. This is precisely
> the air-gapped/sovereign case `pii-svc`'s pre-mounted model cache and
> fail-soft NER target — see [The NER tier](#the-ner-tier). **Presidio** stands
> in as the runnable NER comparator (spaCy, fetched from GitHub, not HF).

## TL;DR

* **`pii-svc` is the fastest and leanest by a wide margin** — **33 MB/s**, ~2.9×
  worka, ~4.9× cloakrs, ~28× DataFog, and ~3,400× Presidio, in the **smallest
  memory footprint (5.9 MB)** with an **instant cold start**.
* **`pii-svc` is precision-first**: 0.97 precision on the headline set, **0.98
  overall, 19 false positives** in 600 documents — second only to cloakrs's
  flawless run.
* **`pii-svc` uniquely covers Australian identifiers** (TFN/ABN/Medicare; even
  Presidio's default config has none) and is the **strongest credential
  detector** among the PII libraries.
* **As a secret scanner it wins decisively**: `pii-svc scan` hits **0.92 recall
  at 21 ms / 8.6 MB**, vs trufflehog **0.11 @ 2,360 ms / 181 MB** and rusty-hog
  **0.40 @ 116 ms / 23 MB**.
* **It trades breadth for focus.** It is AU-phone-tuned (**100 % of AU numbers,
  0 % of US**), IPv4-only, and has no SSN/IBAN/URL recognizers. **cloakrs** is
  the most accurate and broadest *deterministic* detector (best F1, zero FPs);
  **Presidio** adds real contextual NER (people/locations) at a steep
  speed/memory cost; **DataFog** and **worka** trade precision for recall.

## Track A — PII detection

### Performance & resource usage

Median of 5 trials (3 for Presidio); single-threaded, in-process, release builds.

| tool | lang | throughput (MB/s) | rel. speed | latency (µs/doc) | peak RSS (MB) | cold start (ms) |
|---|---|---:|---:|---:|---:|---:|
| **pii-svc** | rust | **33.1** | **1.00×** | **4.8** | **5.9** | **0.0** |
| worka | rust | 11.3 | 0.34× | 14.1 | 7.1 | 8.4 |
| cloakrs | rust | 6.8 | 0.21× | 23.3 | 8.0 | 0.0 |
| datafog | python | 1.2 | 0.04× | 132.6 | 32.9 | 160 |
| presidio | python | 0.01 | 0.0003× | 16,196 | 784.7 | 3,373 |

`pii-svc` is the throughput and footprint leader on every measure. The gap to
the Python tools is two orders of magnitude; Presidio's spaCy NER costs ~16 ms
and ~785 MB per process — the price of the contextual entities it (alone here)
can detect.

### Accuracy — headline (universal-4: EMAIL, PHONE, CREDIT_CARD, IP_ADDRESS)

The fair apples-to-apples set: every tool supports all four. Micro-averaged,
span-level, IoU ≥ 0.5. "overall precision" / "FPs" are across *all* of the
tool's detections (how noisy it is on the full corpus). See
[methodology](#methodology) for what counts as a false positive vs type
confusion.

| tool | precision | recall | F1 | overall precision | true FPs | type-confusions |
|---|---:|---:|---:|---:|---:|---:|
| **pii-svc** | 0.973 | 0.803 | 0.880 | **0.981** | **19** | 28 |
| worka | 0.609 | 0.990 | 0.754 | 0.617 | 651 | 394 |
| **cloakrs** | **1.000** | 0.895 | **0.945** | **1.000** | **0** | 28 |
| datafog | 0.741 | 0.903 | 0.814 | 0.732 | 322 | 190 |
| presidio | 0.870 | 0.980 | 0.922 | 0.550 | 935 | 1,217 |

**cloakrs wins accuracy** (best F1, zero false positives). **pii-svc is the
precision runner-up** with the cleanest output of the high-recall tools.
`pii-svc`'s lower recall is two specific, explainable gaps, not noise:

* **Phone is locale tuning, not quality.** pii-svc detects **101/101 (100 %) of
  AU phone numbers and 0/133 of US numbers**. cloakrs/DataFog are the mirror
  image (51 % AU, 100 % US); Presidio's `phonenumbers` lib gets both (98 % / 90 %).
* **IPv4-only:** pii-svc (and DataFog) score 0.83 on IP because ~17 % of the
  planted IPs are IPv6, which they don't parse; worka and Presidio do.

### Accuracy — per-family recall

Recall over the families actually planted in the corpus. `—` = the tool emits no
such type. `(NER)` marks contextual entities the deterministic tier can't be
expected to win.

| family | pii-svc | worka | cloakrs | datafog | presidio |
|---|---:|---:|---:|---:|---:|
| EMAIL | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| PHONE | 0.432 | 0.966 | 0.791 | 0.791 | 0.927 |
| CREDIT_CARD | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| IP_ADDRESS | 0.829 | 1.000 | 0.791 | 0.829 | 1.000 |
| SSN | — | 1.000 | 1.000 | 1.000 | 1.000 |
| IBAN | — | — | 0.979 | — | 0.495 |
| URL | — | 1.000 | 1.000 | — | 1.000 |
| **CREDENTIAL** | **0.917** | — | 0.509 | — | — |
| **AU_TFN** | **0.461** | — | — | — | — |
| **AU_ABN** | **0.446** | — | — | — | — |
| **AU_MEDICARE** | **0.532** | — | — | — | — |
| PERSON *(NER)* | — | — | 0.890 | — | **0.981** |
| ADDRESS *(NER)* | — | — | 1.000 | — | — |

* **pii-svc is the only tool that detects Australian TFN/ABN/Medicare at all.**
  Its ~0.45–0.53 recall is a *format* limit, not a coverage one: it keys on
  contiguous digit runs (`\b\d{8,11}\b`), so it catches `123456782` but not the
  spaced `123 456 782` (the corpus emits both 50/50). Widening that regex would
  lift these to ~1.0 — a concrete, cheap improvement this benchmark surfaces.
* **pii-svc leads credential recall (0.92)**; cloakrs's API-key recognizer is
  context-gated by design (it needs `api_key=…` nearby and abstains on bare
  tokens — verified), so it only catches AWS keys + JWTs here (0.51).
* **PERSON/ADDRESS** belong to the NER tier: Presidio (spaCy) and cloakrs
  (name dictionary) get them; pii-svc's answer is its GLiNER pass (blocked here).

### Accuracy — per-family precision (where the noise is)

| family | pii-svc | worka | cloakrs | datafog | presidio |
|---|---:|---:|---:|---:|---:|
| EMAIL | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| PHONE | 0.842 | 0.363 | 1.000 | 0.629 | 0.640 |
| CREDIT_CARD | 1.000 | 1.000 | 1.000 | **0.552** | 1.000 |
| IP_ADDRESS | 1.000 | 0.581 | 1.000 | 1.000 | 1.000 |
| SSN | — | 1.000 | 1.000 | 0.683 | 0.683 |

| tool | true FPs | type-confusions | top phantom families (emitted where nothing was planted) |
|---|---:|---:|---|
| pii-svc | **19** | 28 | — |
| worka | 651 | 394 | HOSTNAME (170), ITIN (17) |
| cloakrs | **0** | 28 | — |
| datafog | 322 | 190 | ZIP (92) |
| presidio | 935 | 1,217 | DATE (803), DRIVER_LICENSE (301), BANK_ACCOUNT (219) |

* **DataFog doesn't Luhn-validate**: credit-card precision 0.55 — it flags the
  invalid-checksum distractor cards (and its SSN recognizer is loose, 0.68).
* **worka's default preset is greedy**: its phone recognizer fired 910 times
  (234 planted) — precision 0.36 — and it invents 170 `HOSTNAME` spans. It is
  configurable/"capability-aware"; this is the out-of-box `default_recognizers()`.
* **Presidio is high-recall, high-noise**: 803 spurious `DATE_TIME`s, 301
  `US_DRIVER_LICENSE`s and 219 `US_BANK_NUMBER`s on bare digit runs — hence
  overall precision 0.55. Tunable via its recognizer registry, but this is the
  default `AnalyzerEngine`.
* **pii-svc and cloakrs are the clean ones**: 19 and 0 false positives in 600
  documents, thanks to checksum/Luhn validation on every numeric identifier.

## Track B — secret scanning

`pii-svc scan` is pitched as a "sovereign trufflehog/gitleaks replacement."
Here it scans a directory of files packed from the same corpus (one document per
line), scored at **line granularity** against the **177 planted credential
lines** (API keys, AWS keys, JWTs). trufflehog runs with verification off (shape
parity); rusty-hog runs `duroc_hog --entropy`, with its non-credential ruleset
entries (e.g. email) filtered out.

| scanner | scan time (ms) | steady MB/s | peak RSS (MB) | recall | precision | TP / FP / FN |
|---|---:|---:|---:|---:|---:|---|
| **pii-svc scan** | **21** | **15.0** | **8.6** | **0.921** | 1.000 | 163 / 0 / 14 |
| trufflehog | 2,360 | 0.76 | 180.6 | 0.107 | 1.000 | 19 / 0 / 158 |
| rusty-hog (duroc) | 116 | 6.4 | 23.0 | 0.395 | 1.000 | 70 / 0 / 107 |

**`pii-svc scan` dominates this track** — ~110× faster than trufflehog, ~5×
faster than rusty-hog, ~20× leaner than trufflehog, and by far the highest
recall, with zero false positives. Its 14 misses are mostly SendGrid `SG.`
keys, a prefix it doesn't yet carry.

**This is fair to read carefully, though:** trufflehog's low recall here is *by
design*. It is **verification-first and provider-specific** — ~800 detectors
keyed to exact real-world key formats, built to confirm secrets with a live API
call. Randomly-generated keys that don't match a known provider's pattern won't
be caught, and the thing it is actually best at (verified, near-zero-FP secret
detection on real repos) is not what a synthetic-shape recall test measures. The
honest summary: **for fast, dependency-free, high-recall *shape* detection in a
sovereign/offline setting, `pii-svc scan` is excellent; for verified secrets
across hundreds of named providers, trufflehog remains the specialist.**

## The NER tier

`pii-svc`'s fourth pass is **contextual NER**: a GLiNER-PII ONNX model via
`gline-rs` — its answer for the entities regex can't catch (person names, street
addresses, organizations). Two comparisons depend on it and **could not run
here**, because every path needs a HuggingFace download and `huggingface.co` is
not in the egress allowlist (`x-deny-reason: host_not_allowed`, confirmed for
the API, the `resolve` endpoint, and the `hf-mirror.com` mirror):

1. **`pii-svc` with NER enabled** — its real full-pipeline PERSON/ADDRESS
   accuracy. Here it ran **fail-soft** (deterministic passes only): it logs a
   warning and keeps serving rather than crashing — the designed behaviour.
2. **A standalone GLiNER runner** (`benchmarks/runners/gliner_runner.py`). Note
   GLiNER *is the engine `pii-svc` integrates*, so this is partly
   "pii-svc-with-its-own-model" in isolation.

Far from a gap, this is a live demonstration of the problem `pii-svc` targets:
in a no-egress deployment you must **pre-mount the model** into `HF_HOME`, and
the service degrades gracefully when you don't. Presidio (spaCy, via GitHub)
represents the contextual dimension above. To run the full NER tier, allowlist
`huggingface.co` + `cdn-lfs.huggingface.co` (and start a fresh session so the
egress policy applies) or pre-populate the cache — the harness then runs it
unchanged.

## Methodology

**Corpus** (`benchmarks/corpus/gen_corpus.py`). Documents mix realistic PII with
filler and distractors. Identifiers are **checksum-valid** — Luhn cards, AU
TFN/ABN/Medicare (real weighted-mod algorithms), IBANs (ISO 13616 mod-97), US
SSNs (valid ranges) — so a miss reflects coverage, not a malformed sample.
Numeric IDs appear in both contiguous and spaced forms. Every document may carry
**distractors** (invalid-Luhn cards, out-of-range SSNs, malformed IPs, version
strings) with no gold label, so firing on them costs precision. ASCII-only, so a
Rust byte offset equals a Python character offset — the cross-language
comparison is exact.

**Runners.** Each tool runs through its **native in-process API** (Track A) or
**native CLI** (Track B); no HTTP biases the library numbers. Each self-reports
timing and peak RSS (`/proc/self/status` VmHWM). Rust competitors are pinned by
git revision; `pii-core` is built `--no-default-features` (deterministic tier).

**Scoring** (`benchmarks/scorer.py`). Raw types map to a common **family schema**
(auditable, in-source); credential sub-types collapse into one `CREDENTIAL`
family so labelling an AWS key `API_KEY` still earns credit. A **true positive**
shares a family with a gold span and overlaps it IoU ≥ 0.5 (one-to-one, greedy).
An unmatched detection overlapping **no** gold span is a **false positive** (it
fired on clean text or an invalid distractor); one overlapping a **different**
family is **type confusion** (tracked, excluded from precision — mislabelling
real PII ≠ inventing it).

## Caveats & threats to validity

* **Synthetic corpus** — controls ground truth and checksum validity, but is not
  real leaked data; treat recall/precision as *relative* signals between tools.
* **Synthetic keys penalise verification-first scanners** (trufflehog) — see
  Track B.
* **Locale tuning cuts both ways** — AU vs US phone formats, US-style SSNs.
* **Contextual NER absent** (HF blocked) — PERSON/ADDRESS reflect only
  dictionary (cloakrs) and spaCy (Presidio), not the neural pass pii-svc/DataFog
  would use.
* **Single-threaded, in-process throughput** — pii-svc's HTTP service adds
  per-request overhead not shown; cloakrs ships `rayon` for parallel scans this
  single-doc loop doesn't exercise; competitors' presets are tunable.

## Reproduce

See [`benchmarks/README.md`](benchmarks/README.md):
`cd benchmarks/runners && cargo build --release`, then
`python3 corpus/gen_corpus.py`, `python3 run_bench.py && python3 scorer.py`
(Track A), and `python3 scan_bench.py` (Track B).

## Appendix — versions

| tool | version / revision |
|---|---|
| pii-svc / pii-core | this repo @ `f61c147` (deterministic build) |
| worka-ai/pii | `44cdeb5` (default features) |
| cloakrs | `0.3.0` @ `98ff2cf` (US locale) |
| DataFog | `4.5.0a2` @ `0b931da` (regex engine) |
| Microsoft Presidio | presidio-analyzer `2.2.362`, spaCy `en_core_web_lg`, spacy `3.8.14` |
| trufflehog | `36d680a` (filesystem, `--no-verification`) |
| rusty-hog (duroc_hog) | `1.0.11` @ `d65f94b` (`--entropy`) |

Host: 4 vCPU, 15 GiB RAM, Linux x86-64. Rust release (`lto=true`,
`codegen-units=1`), Python 3.11, Go 1.24.
