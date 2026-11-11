# terredactal vs Microsoft Presidio: head-to-head on a synthetic corpus

Date of run: 2026-11-11. Measured on terredactal detector commit `f7a5ee3` (the fix commit on top of
`20f75a6`; the harness is in `e7dcf63`). Everything below was produced by `reproduce.sh`.

## What the corpus is, and what it is not

The corpus is **synthetic and generated**. `gen_corpus.py` builds 2000 documents from templates
(e-mails, support tickets, clinical notes, invoices, logs, config files) with fixed seed `20261111`.
Names are combinations from small lists, e-mail and URL hosts are under `example.com/.org/.net`,
phone numbers come from reserved fiction blocks, IPs are private or documentation ranges, and identifier
numbers have valid check digits but are not taken from any person.

So these numbers measure **these recognizers on these patterns**. They say nothing about real-world text.
Names (PERSON) and addresses (LOCATION) are the hard class and are the least representative here: the
gold names are drawn from a short list, and neither tool's name recognition is tested on the variety of
real names. PERSON and LOCATION are reported separately and are not in the headline.

Corpus facts (`corpus/manifest.json`): 2000 documents, 681,518 UTF-8 bytes, 490 documents with non-ASCII
text, 6 genres, 13 gold entity types (6,307 gold spans in total over the AU-enabled headline,
5,146 in the default headline), 9 hard-negative categories (lookalike TFN, ABN, card and Medicare
numbers that fail their checksum; UUIDs; git SHAs; version strings; timestamps; order numbers).
Gold offsets are code points; terredactal emits byte offsets, converted by the scorer.

## Versions and machine

| item | value |
|---|---|
| Python (venv) | 3.13.18 |
| presidio-analyzer / presidio-anonymizer | 2.2.366 / 2.2.366 |
| spaCy / en_core_web_lg | 3.8.18 / 3.8.0 |
| tldextract | 5.4.0 (bundled suffix list; no network) |
| rustc / cargo | 1.97.0 (2d8144b78) / 1.97.0 |
| terredactal | `f7a5ee3` (base `20f75a6`); `pii-svc` example `presidio_h2h`, `--no-default-features`, `--release --locked` |
| CPU | Intel(R) Xeon(R) Processor @ 2.30GHz, 4 cores (`/proc/cpuinfo`, `nproc`) |
| Load | shared VM; other builds ran on the machine during the session. Each measured run was sequential and nothing else was started by the harness, but background load is not controlled. |

Network: the Presidio runner refuses non-loopback sockets and counts attempts; all three Presidio
runs recorded `network_attempts: 0`.

## Systems compared

- **presidio-default**: `AnalyzerEngine()` with no arguments (Presidio's shipped configuration; spaCy NER for PERSON and LOCATION; no AU recognizers).
- **presidio-au**: default plus the four AU recognizers Presidio ships disabled (AU_ABN, AU_ACN, AU_TFN, AU_MEDICARE) and AU added to the phone region list. Strongest stock configuration.
- **presidio-patterns**: the AU set with the spaCy NER removed (blank tokenizer). Pattern recognizers only.
- **terredactal-det**: the deterministic tier (regex, checksum, credential and international ID patterns). **No NER** in this run.

## Reproduce

```sh
# any interpreter with presidio-analyzer, presidio-anonymizer, tldextract, spaCy and en_core_web_lg
PRESIDIO_PY=/path/to/venv/bin/python \
CARGO_TARGET_DIR=/path/to/target \
bash benchmarks/presidio-h2h/reproduce.sh
```

`reproduce.sh` self-tests the generator, regenerates the corpus and checks `CHECKSUMS`, builds the
terredactal example, regenerates `inventory.json` from the installed Presidio registry, runs the
throughput runs (Presidio 3 sweeps, terredactal 5 sweeps, findings written once), runs the dedicated
peak-RSS runs and five cold-start runs per tool, then scores everything with `score.py` and writes
`results/results.md`, `results/results.json` and `results/perf.md`. Raw timing output is in
`results/raw/`. Findings go to `work/` (git-ignored).

Individual commands, if you need them:

```sh
python3 score.py --gold corpus/gold.jsonl --corpus corpus/corpus.jsonl --inventory inventory.json \
  --run presidio-default=presidio:FINDINGS.gz --run terredactal-det=terredactal:FINDINGS.jsonl \
  --pair presidio-default:terredactal-det --out-md results/results.md --out-json results/results.json
python3 perf.py results/raw > results/perf.md
```

## Method

- **Matching**: one-to-one per document and per type. *Exact*: identical `[start, end)`. *Relaxed*: same type and
  overlap at least 50% of the gold span's length; greedy by overlap ratio, so one prediction satisfies at most one gold span.
- **Metrics**: P = TP / predictions (0 when there are none), R = TP / gold, F1 = 2PR/(P+R); micro-averaged over the scored types.
- **Scored set**: for each pair, a type is in the headline only if it is gold in the corpus **and** supported by both systems
  (`inventory.json`). Types supported by one system only are in their own table and are not misses for the other.
- **Inventory**: Presidio's supported types are read from each analyzer's registry (`inventory.py`). terredactal's are the
  native names in the non-test part of `crates/pii-core/src/detect.rs`, excluding NER-only names. `score.py` stops if a
  system emits a type not in its inventory. None did.
- **Hard negatives**: a prediction of a headline type overlapping a hard-negative span by at least one code point.
- **Self-check**: gold fed back as predictions scores 1.000 for every type (checked on every run).
- **Presidio thresholds**: score threshold 0.0 (Presidio's default), resolved with Presidio's own conflict resolution and
  adjacent-entity merge (`AnonymizerEngine` internals, as in `run_presidio.py`).

## Results

### Headline (after the detector fixes)

Micro-averaged over the scored set of each pair. Exact = identical span; relaxed = overlap >= 50%.

| pair | system | scored types | exact P | exact R | exact F1 | relaxed P | relaxed R | relaxed F1 | gold | hard-neg FP |
|---|---|---|---|---|---|---|---|---|---|---|
| vs presidio-default | presidio-default | 7 | 0.723 | 0.842 | 0.778 | 0.805 | 0.938 | 0.867 | 5146 | 525 |
| vs presidio-default | terredactal-det | 7 | 0.997 | 1.000 | 0.998 | 0.997 | 1.000 | 0.998 | 5146 | 17 |
| vs presidio-au | presidio-au | 10 | 0.821 | 0.869 | 0.844 | 0.896 | 0.947 | 0.921 | 6307 | 549 |
| vs presidio-au | terredactal-det | 10 | 0.994 | 1.000 | 0.997 | 0.994 | 1.000 | 0.997 | 6307 | 35 |
| vs presidio-patterns | presidio-patterns | 10 | 0.801 | 0.901 | 0.848 | 0.871 | 0.980 | 0.922 | 6307 | 771 |
| vs presidio-patterns | terredactal-det | 10 | 0.994 | 1.000 | 0.997 | 0.994 | 1.000 | 0.997 | 6307 | 35 |

Scored types: default pair = CREDIT_CARD, EMAIL, IBAN, IP_ADDRESS, PHONE, URL, US_SSN; AU pairs add AU_ABN, AU_MEDICARE, AU_TFN.

**Supported by one tool only** (not counted against the other):
- Presidio only (default and AU pairs): PERSON (2773 gold), LOCATION (939 gold); exact F1 0.788 and 0.753 for presidio-default.
- Presidio AU only: AU_ACN (379 gold), exact F1 0.984 for presidio-au.
- terredactal only (default pair): AU_ABN, AU_MEDICARE, AU_TFN. Exact F1 1.000, 0.973, 1.000.

### Per type (exact match, P / R / F1)

| type | gold | presidio-default | presidio-au | presidio-patterns | terredactal-det |
|---|---|---|---|---|---|
| AU_ABN | 481 | n/a | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| AU_ACN | 379 | n/a | 0.969 / 1.000 / 0.984 | 0.969 / 1.000 / 0.984 | n/a (not detected by terredactal) |
| AU_MEDICARE | 328 | n/a | 1.000 / 0.957 / 0.978 | 1.000 / 0.960 / 0.980 | 0.948 / 1.000 / 0.973 |
| AU_TFN | 352 | n/a | 0.962 / 0.997 / 0.979 | 0.962 / 1.000 / 0.981 | 1.000 / 1.000 / 1.000 |
| CREDIT_CARD | 462 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| EMAIL | 1573 | 0.885 / 0.862 / 0.873 | 0.885 / 0.862 / 0.873 | 0.887 / 0.887 / 0.887 | 1.000 / 1.000 / 1.000 |
| IBAN | 389 | 0.997 / 0.900 / 0.946 | 0.997 / 0.900 / 0.946 | 0.997 / 0.910 / 0.952 | 1.000 / 1.000 / 1.000 |
| IP_ADDRESS | 893 | 1.000 / 0.966 / 0.983 | 1.000 / 0.966 / 0.983 | 1.000 / 0.982 / 0.991 | 1.000 / 1.000 / 1.000 |
| LOCATION | 939 | 0.699 / 0.816 / 0.753 | 0.701 / 0.816 / 0.754 | n/a | n/a (no NER) |
| PERSON | 2773 | 0.794 / 0.782 / 0.788 | 0.794 / 0.782 / 0.788 | n/a | n/a (no NER) |
| PHONE | 1044 | 0.519 / 0.815 / 0.634 | 0.630 / 0.815 / 0.711 | 0.605 / 0.946 / 0.738 | 0.984 / 1.000 / 0.992 |
| URL | 519 | 0.314 / 0.356 / 0.334 | 0.314 / 0.356 / 0.334 | 0.318 / 0.368 / 0.341 | 1.000 / 1.000 / 1.000 |
| US_SSN | 266 | 0.477 / 0.996 / 0.645 | 0.736 / 0.996 / 0.847 | 0.613 / 1.000 / 0.760 | 1.000 / 1.000 / 1.000 |

The relaxed per-type table is in `results/results.md`. Relaxed matching mostly widens the gap for Presidio on
EMAIL, URL and PHONE, because Presidio's spans are often off by a few characters rather than missing.

### Speed and memory

From `results/perf.md`. Throughput is the median of in-process sweeps over the whole corpus; for Presidio the sweep
is `analyzer.analyze` per document, for terredactal it is `engine.redact` per document (detection plus redaction
output), so the two are not identical operations. MB/s uses UTF-8 bytes.

| tool | docs/s | MB/s | peak RSS (1 sweep, no output) | cold start (median of 5) |
|---|---|---|---|---|
| Presidio, shipped defaults | 80 | 0.03 | 781 MB | 2.20 s |
| Presidio, defaults + AU | 77 | 0.03 | 781 MB | 2.11 s |
| Presidio, pattern recognizers only | 235 | 0.08 | 135 MB | 1.18 s |
| terredactal, det arm (no NER) | 110,200 | 37.6 | 13 MB | 0.016 s |

Cold start is spawn to first result, measured by `rss_run.py` around a fresh process (includes imports and
analyzer or engine construction). Peak RSS is `ru_maxrss` of the child process (`getrusage`); `/usr/bin/time`
is not installed on this machine, so the wrapper is `rss_run.py`.

## Before and after the detector fixes

Same corpus, same gold, same scorer; only the terredactal findings changed. The "before" file is
`results/before_detector_fixes.md` (built from `20f75a6`).

| pair | terredactal exact F1 before | after | relaxed F1 before | after | hard-neg FP before | after |
|---|---|---|---|---|---|---|
| vs presidio-default | 0.892 | 0.998 | 0.995 | 0.998 | 15 | 17 |
| vs presidio-au | 0.899 | 0.997 | 0.983 | 0.997 | 108 | 35 |

Per type, the largest exact-match changes were IBAN (R 0.35 to 1.00), URL (R 0.73 to 1.00), PHONE (F1 0.846 to 0.992)
and AU_MEDICARE (P 0.733 to 0.948). Presidio's numbers are identical in both files.

The four detector fixes (commit `f7a5ee3`, each with unit tests in `crates/pii-core`):

1. IBAN span ended on a trailing space (`[A-Z0-9 ]{10,42}\b`); the pattern now ends on an alphanumeric character.
2. URL span included a sentence-final period; the last character can no longer be sentence punctuation.
3. Phone: the leading `(` was dropped for `(404) 555-0160` and `(02) 5550 8838`. Balanced-parenthesis
   NANP row and an AU parser that starts at the parenthesis.
4. Medicare: numbers must begin with 2 to 6 (the 10-digit timestamps and `04` mobiles were flagged); the spaced
   4-5-1 layout is one pattern, since the matcher takes the first accepting end and a 4-5 alternative cut it to nine digits.
   UK NHS needs the word "nhs" within the context window; a bare 10-digit run that passes the NHS check digit by
   chance was otherwise reported as UK_NHS and took 29 gold PHONE / AU_MEDICARE spans.

Hard-negative FP on the default pair went **up** from 15 to 17. All of it is PHONE predictions over 11-digit
ABN-lookalike negatives (15 before, 17 after). I did not isolate the mechanism, and I did not tune it away.

## What terredactal loses on

- **PERSON and LOCATION**: terredactal's deterministic tier has no NER, so it cannot find names or places. Presidio's
  spaCy NER gets PERSON relaxed F1 0.937 and LOCATION 0.763. This run does not measure terredactal's NER tier (see Not run).
- **AU_ACN**: terredactal does not detect ACN at all (379 gold, 0 recall). Presidio-au gets F1 0.984.
- **Medicare false positives**: the 18 AU_MEDICARE false positives are all 11-digit ABN-lookalike numbers that pass
  the Medicare check digit by chance (the 11-digit bare-run Medicare form is a detector design choice; left unchanged).
- **Ambiguity between 10-digit validators**: a bare 10-digit number that passes both the NHS and Medicare checks is
  resolved by context only now (NHS keyword). Without the keyword, the Medicare or phone reading wins.
- **Presidio's AU and default recognizers** are much noisier on this corpus (e.g. default PHONE precision 0.519, US_SSN
  precision 0.477): the headline reflects that, and not a claim about Presidio in general, which would need configuration per use case.

## Not run

- **terredactal with NER (GLiNER)**: not run. The example's `ner` arm exits with "pii-core built without the `ner`
  feature"; the build needs the feature and the model, the Hugging Face cache under the scratchpad was empty, and there
  is no network access to download it. The NER row is absent for that reason.
- **Real-text evaluation**: not run and not possible here.

## Files

- `gen_corpus.py`: generator (`--self-test` checks the checksum and PRNG vectors).
- `corpus/corpus.jsonl`, `corpus/gold.jsonl`, `corpus/manifest.json`, `CHECKSUMS`: the generated corpus (about 2 MB, under the 5 MB limit).
- `run_presidio.py`: Presidio runner (arms `default`, `au`, `patterns`).
- `crates/pii-svc/examples/presidio_h2h.rs`: terredactal runner (arms `det`, `ner`).
- `inventory.py`, `inventory.json`: supported types per system.
- `score.py`: the single scorer.
- `perf.py`, `rss_run.py`: timing summary and RSS wrapper.
- `reproduce.sh`: end-to-end run.
- `results/results.md`, `results/results.json`, `results/perf.md`, `results/before_detector_fixes.md`, `results/raw/`: outputs.
