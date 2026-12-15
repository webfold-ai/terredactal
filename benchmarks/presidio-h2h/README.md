# terredactal vs Microsoft Presidio: head-to-head on a synthetic corpus, hand-written sets and public corpora

The corpora generated or hand-written for this comparison are **synthetic**. Every number below names its receipt: the headline, speed and
NER-tier tables are re-measured at the merged head on 2026-12-15 in one ephemeral container with Presidio installed from PyPI
([`../rerun/2026-12-15/`](../rerun/2026-12-15/README.md): machine line, commands, raw output); the hand-written-set and public-corpus tables carry
their own dates and reports under `results/`.

First run 2026-11-11 on detector commit `f7a5ee3`, updated 2026-11-13 with the detector and NER tier built from `99ba617` (those tables are
kept under `results/`), re-run at `84347dc5ee4b` on 2026-12-15. The accuracy figures did not move between the three; the speed figures did, with the
machine, and the rerun's are the ones quoted below. The files under `results/` were produced by `reproduce.sh`, `reproduce_ner.sh` and
`score_public.sh`; the files under `../rerun/2026-12-15/` by its `rerun.sh`.

## What the corpus is, and what it is not

The corpus is **synthetic and generated**. `gen_corpus.py` builds 2000 documents from templates
(e-mails, support tickets, clinical notes, invoices, logs, config files) with fixed seed `20261111`.
Names are combinations from small lists, e-mail and URL hosts are under `example.com/.org/.net`,
phone numbers come from reserved fiction blocks, IPs are private or documentation ranges, and identifier
numbers have valid check digits but are not taken from any person.

So these numbers measure **these recognizers on these patterns**; real-world text is a different distribution.
Names (PERSON) and addresses (LOCATION) are the hard class and are the least representative here: the
gold names are drawn from a short list, and neither tool's name recognition is tested on the variety of
real names. PERSON and LOCATION are reported separately from the pattern headline (see "Names, places and the NER tier").

Corpus facts (`corpus/manifest.json`): 2000 documents, 681,518 UTF-8 bytes, 490 documents with non-ASCII
text, 6 genres, 13 gold entity types (10,398 gold spans in all: 6,686 over the 11 pattern types of the AU headline, 5,146 over the 7 of the
default headline, plus 2,773 PERSON and 939 LOCATION), 9 hard-negative categories (lookalike TFN, ABN, card and Medicare
numbers that fail their checksum; UUIDs; git SHAs; version strings; timestamps; order numbers).
Gold offsets are code points; terredactal emits byte offsets, converted by the scorer.

## Versions and machine

Rerun of 2026-12-15 ([`../rerun/2026-12-15/machine.txt`](../rerun/2026-12-15/machine.txt)):

| item | value |
|---|---|
| Python (venv) | 3.13.5 |
| presidio-analyzer / presidio-anonymizer | 2.2.366 / 2.2.366 (from PyPI) |
| spaCy / en_core_web_lg | 3.8.21 / 3.8.0 |
| tldextract | 5.4.0 (bundled suffix list; no network) |
| torch / transformers (the `transformers` arm) | 2.15.0 (CPU) / 4.57.6 |
| rustc / cargo | 1.100.1 / 1.100.1 |
| terredactal | `84347dc5ee4b`; `pii-svc` example `presidio_h2h`, `--no-default-features` for `det` and `resonance`, the `ner` feature for `ner`, both `--release --locked` |
| CPU | 12th Gen Intel(R) Core(TM) i7-12700KF, 4 vCPUs (host cpuset 0,7,11,16) in an ephemeral unprivileged LXC container, 6,144 MB |
| Load | nothing else ran in the container (cpulimit 4); the host's 1-minute load average, read by every run before its timed sweeps (`loadavg_before` in the 16 `raw/*.stats` files), ranged from 1.44 to 3.26 |

The 11 to 13 November runs used Python 3.13.18, presidio 2.2.366, spaCy 3.8.18 / 3.8.0, rustc 1.97.0, on a shared virtual machine
("Intel(R) Xeon(R) Processor @ 2.30GHz", 4 cores, other builds running during the session).

Network: the Presidio runner refuses non-loopback sockets and counts attempts; all three Presidio
runs recorded `network_attempts: 0`.

## Systems compared

- **presidio-default**: `AnalyzerEngine()` with no arguments (Presidio's shipped configuration; spaCy NER for PERSON and LOCATION; no AU recognizers).
- **presidio-au**: default plus the four AU recognizers Presidio ships disabled (AU_ABN, AU_ACN, AU_TFN, AU_MEDICARE) and AU added to the phone region list. Strongest stock configuration.
- **presidio-patterns**: the AU set with the spaCy NER removed (blank tokenizer). Pattern recognizers only.
- **terredactal-det**: the deterministic tier (regex, checksum, credential and international ID patterns, AU_ACN). No NER.
- **terredactal-ner**: the deterministic tier plus the optional NER tier (GLiNER-PII, ONNX) and the PERSON layout cues; **terredactal-ner-before-cues** is the same without the cues (13 November only). Also Presidio's `transformers` arm for names and places (hand-written and public sets only).
- **terredactal-resonance**: the resonance web alone (`--arm resonance`), scored without types by `resonance_score.py`; the [benchmark index](../README.md#the-resonance-web) carries its figures and [`docs/RESONANCE.md`](../../docs/RESONANCE.md) its design.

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

### Headline

Micro-averaged over the scored set of each pair. Exact = identical span; relaxed = overlap >= 50%. Re-run 2026-12-15 at `84347dc5ee4b`; identical to 13 November.
Raw output: [`../rerun/2026-12-15/results.md`](../rerun/2026-12-15/results.md), `results.json`.

| pair | system | scored types | exact P | exact R | exact F1 | relaxed P | relaxed R | relaxed F1 | gold | hard-neg FP |
|---|---|---|---|---|---|---|---|---|---|---|
| vs presidio-default | presidio-default | 7 | 0.723 | 0.842 | 0.778 | 0.805 | 0.938 | 0.867 | 5,146 | 525 |
| vs presidio-default | terredactal-det | 7 | 0.997 | 1.000 | 0.998 | 0.997 | 1.000 | 0.998 | 5,146 | 17 |
| vs presidio-au | presidio-au | 11 | 0.830 | 0.876 | 0.852 | 0.900 | 0.950 | 0.924 | 6,686 | 561 |
| vs presidio-au | terredactal-det | 11 | 0.995 | 1.000 | 0.997 | 0.995 | 1.000 | 0.997 | 6,686 | 35 |
| vs presidio-patterns | presidio-patterns | 11 | 0.809 | 0.907 | 0.855 | 0.876 | 0.981 | 0.925 | 6,686 | 783 |
| vs presidio-patterns | terredactal-det | 11 | 0.995 | 1.000 | 0.997 | 0.995 | 1.000 | 0.997 | 6,686 | 35 |

Scored types: default pair = CREDIT_CARD, EMAIL, IBAN, IP_ADDRESS, PHONE, URL, US_SSN; the AU and patterns pairs add AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN.

**Supported by one tool only** (not counted against the other):
- Presidio only in these tables: PERSON (2,773 gold), LOCATION (939 gold); exact F1 0.788 and 0.754 for presidio-au. terredactal's NER tier is compared on them below.
- terredactal only (default pair): AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN. Exact F1 1.000, 1.000, 0.973, 1.000.

### Per type (exact match, P / R / F1)

| type | gold | presidio-default | presidio-au | presidio-patterns | terredactal-det | terredactal-ner |
|---|---|---|---|---|---|---|
| AU_ABN | 481 | n/a | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| AU_ACN | 379 | n/a | 0.969 / 1.000 / 0.984 | 0.969 / 1.000 / 0.984 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| AU_MEDICARE | 328 | n/a | 1.000 / 0.957 / 0.978 | 1.000 / 0.960 / 0.980 | 0.948 / 1.000 / 0.973 | 0.948 / 1.000 / 0.973 |
| AU_TFN | 352 | n/a | 0.962 / 0.997 / 0.979 | 0.962 / 1.000 / 0.981 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| CREDIT_CARD | 462 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| EMAIL | 1,573 | 0.885 / 0.862 / 0.873 | 0.885 / 0.862 / 0.873 | 0.887 / 0.887 / 0.887 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| IBAN | 389 | 0.997 / 0.900 / 0.946 | 0.997 / 0.900 / 0.946 | 0.997 / 0.910 / 0.952 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| IP_ADDRESS | 893 | 1.000 / 0.966 / 0.983 | 1.000 / 0.966 / 0.983 | 1.000 / 0.982 / 0.991 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| LOCATION | 939 | 0.699 / 0.816 / 0.753 | 0.701 / 0.816 / 0.754 | n/a | n/a | 0.939 / 0.836 / 0.885 |
| PERSON | 2,773 | 0.794 / 0.782 / 0.788 | 0.794 / 0.782 / 0.788 | n/a | n/a | 0.999 / 0.974 / 0.986 |
| PHONE | 1,044 | 0.519 / 0.815 / 0.634 | 0.630 / 0.815 / 0.711 | 0.605 / 0.946 / 0.738 | 0.984 / 1.000 / 0.992 | 0.984 / 1.000 / 0.992 |
| URL | 519 | 0.314 / 0.356 / 0.334 | 0.314 / 0.356 / 0.334 | 0.318 / 0.368 / 0.341 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| US_SSN | 266 | 0.477 / 0.996 / 0.645 | 0.736 / 0.996 / 0.847 | 0.613 / 1.000 / 0.760 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |

The relaxed per-type table is in `results.md`. Relaxed matching mostly widens the gap for Presidio on
EMAIL, URL and PHONE, because Presidio's spans are often off by a few characters rather than missing.

### Speed and memory

From [`../rerun/2026-12-15/perf.md`](../rerun/2026-12-15/perf.md). Throughput is the median of in-process sweeps over the whole corpus; for Presidio the sweep
is `analyzer.analyze` per document, for terredactal it is `engine.redact` per document (detection plus redaction
output), so the two are not identical operations. MB/s uses UTF-8 bytes. Raw output: `../rerun/2026-12-15/raw/`.

| tool | docs/s | MB/s | peak RSS (1 sweep, no output) | cold start (median of 5) |
|---|---|---|---|---|
| Presidio, shipped defaults | 120.6 | 0.04 | 801 MB | 1.40 s |
| Presidio, defaults + AU | 117.7 | 0.04 | 802 MB | 1.38 s |
| Presidio, pattern recognizers only | 316.7 | 0.11 | 156 MB | 0.72 s |
| terredactal, det arm (no NER) | 180,758 | 61.6 | 11 MB | 0.011 s |
| terredactal, resonance web alone | 1,303,220 | 444.1 | 11 MB | 0.002 s |

Against Presidio's shipped defaults, the deterministic tier is 1,499x the throughput (180,758 / 120.6), 73x the memory (801 / 11) and 127x the cold start (1.399 / 0.011); in November the same arithmetic gave 1,378x, 60x and 138x on a slower, loaded machine. On one pinned core (logical CPU 0) over the 2,000 documents joined into one 683,517-byte text, the deterministic tier runs at 63.4 MB/s and the resonance web at 605.9 MB/s (`raw/pinned_one_*.stats`).

**With the language-model tier on, and the same 300 documents for every row** (the first 300 of the corpus, 102,777 bytes; `perf_subset.sh` is the script; `raw/*subset*`, `first_sub_*`). `PII_NER_THREADS=2`; the transformers arm with `OMP_NUM_THREADS=1`.

| tool | docs/s (wall) | docs per CPU-second | peak RSS | cold start (median of 3) |
|---|---|---|---|---|
| terredactal, NER on (patterns + GLiNER-PII `knowledgator/gliner-pii-base-v1.0`, 2 threads) | 7.6 | 3.8 | 1,187 MB | 1.45 s |
| terredactal, NER off (same binary, `--arm det`) | 107,162 | - | 11 MB | 0.012 s |
| terredactal, NER off (binary built without the `ner` feature, whole corpus) | 180,758 | - | 11 MB | 0.011 s |
| Presidio, defaults + AU (spaCy) | 112.2 | 112.6 | 779 MB | 1.44 s |
| Presidio, AU + transformers NER (`stanford-deidentifier-base`, 1 thread) | 5.6 | 5.6 | 1,552 MB | 4.77 s |

**The language-model tier is the slowest and one of the heaviest rows**: 7.6 documents a second and 1,187 MB, slower per CPU-second than Presidio's
transformers arm (5.6) and far slower than its spaCy arm. In November, on a machine with a load average of 8 to 15 on 4 cores, the same tier measured 1.9 documents a second and 1,167 MB.
The 180,758 documents a second is the patterns-only tier; the two tiers are separate builds or arms, and the NER tier is optional. The model
takes 673,414,206 bytes in the Hugging Face cache; the first start, download included, took 17.8 s.

Cold start is spawn to first result, measured by `rss_run.py` around a fresh process (includes imports and
analyzer or engine construction). Peak RSS is `ru_maxrss` of the child process (`getrusage`).

## Before and after the detector fixes

Same corpus, same gold, same scorer; only the terredactal findings changed. The "before" file is
`results/before_detector_fixes.md` (built from `20f75a6`); the "after" column is the 11 November figure, and the rerun of 2026-12-15 reproduces it exactly (`../rerun/2026-12-15/results.md`).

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

## Names, places and the NER tier

Added after the first run. The first run could not load terredactal's language-model tier; it has since been run
(`--arm ner`: the pattern tier plus `knowledgator/gliner-pii-base-v1.0` through ONNX Runtime, from the Hugging Face cache).
Presidio is run two ways for these types: `au` (spaCy `en_core_web_lg`, Presidio's default) and `transformers`
(Presidio's shipped `transformers.yaml`: `StanfordAIMI/stanford-deidentifier-base`, in the same session, offline).

Provenance of each set (every set is in the repository; the commit that added it is older than the first run that used it):

| set | what | written | used for |
|---|---|---|---|
| `devset/` | 241 hand-written sentences | by us, before the NER configuration was fitted | fitting the NER configuration (score threshold 0.4, label handling), which is all it is used for. |
| `handset/` | 244 hand-written sentences, 192 PERSON, 211 LOCATION | `638e62b`, before any NER run on it | held-out: scored with the NER configuration frozen |
| `maildev/` | 33 hand-written e-mail / ticket / form layouts | by us | tuning the PERSON layout cues (greeting, sign-off line, `Assignee:` field) |
| `mailset/` | 33 documents of the same kinds, 22 PERSON, 7 LOCATION | `90f5bce`, after the cues were committed | held-out for the cues; three unannotated place names were fixed in its gold before any run (`0b8c5a2`) |

### PERSON and LOCATION, held-out sentences (`handset/`)

Exact match; P / R / F1. Annotation convention (titles are not part of a name, organisations are not places) is at the top of `handset/sentences.txt`.
The NER configuration was frozen before this set was scored. Re-run 2026-12-15 at `84347dc5ee4b` (identical to 13 November); raw output:
[`../rerun/2026-12-15/handset/handset_*.md`](../rerun/2026-12-15/handset/) with the error lists.

| type | gold | terredactal NER | Presidio, spaCy | Presidio, transformers |
|---|---|---|---|---|
| PERSON | 192 | 0.973 / 0.948 / 0.960 | 0.855 / 0.859 / 0.857 | 0.830 / 0.812 / 0.821 |
| LOCATION | 211 | 0.972 / 0.976 / 0.974 | 0.946 / 0.829 / 0.884 | 0.878 / 0.782 / 0.827 |

Relaxed PERSON F1 (the reports' relaxed column): 0.976 terredactal, 0.914 spaCy, 0.942 transformers (the transformers model finds the names but its spans are off more often).
The set is short sentences in the style of a person writing test cases, by the author of the tool being tested. It is a
check on short prose, not a sample of real documents.

### PERSON and LOCATION, e-mail and ticket layouts (`mailset/`), with and without the layout cues

Where the model leaves out the name in a greeting, a sign-off line or an `Assignee:` field, three rules in `crates/pii-core/src/ner.rs`
add it. They were written from `maildev/` and from the PERSON misses on the synthetic corpus below (so the synthetic corpus is not used
to score them), then run once on `mailset/`. The "before cues" column is the 13 November 2026 figure for the commit before the cues (`99ba617^`,
`results/handset/mailset_terredactal_ner_nocue.md`); the other columns are the rerun of 2026-12-15 ([`../rerun/2026-12-15/handset/mailset_*.md`](../rerun/2026-12-15/handset/)).

| type | gold | terredactal NER, before cues (2026-11-13) | terredactal NER, with cues | Presidio, spaCy | Presidio, transformers |
|---|---|---|---|---|---|
| PERSON | 22 | 0.950 / 0.864 / 0.905 | 0.957 / 1.000 / 0.978 | 0.727 / 0.727 / 0.727 | 0.536 / 0.682 / 0.600 |
| LOCATION | 7 | 1.000 / 0.857 / 0.923 | 1.000 / 0.857 / 0.923 | 0.857 / 0.857 / 0.857 | 0.600 / 0.857 / 0.706 |

Twenty-two names is a small sample: one name is 4.5 points of recall. On the cue-tuning set `maildev/` (not held out) the
same change moved PERSON F1 from 0.884 to 0.979 (13 November). The cues add false positives on some public text, see below.

### Synthetic corpus, PERSON and LOCATION

Exact P / R / F1 over the 2,000 documents (2,773 PERSON, 939 LOCATION gold). The names come from a short list and the templates are ours.
Re-run 2026-12-15: [`../rerun/2026-12-15/results-ner.md`](../rerun/2026-12-15/results-ner.md); the before-cues column is 13 November (`results/results.md`).

| type | Presidio, spaCy | terredactal NER, before cues (2026-11-13) | terredactal NER, with cues |
|---|---|---|---|
| PERSON | 0.794 / 0.782 / 0.788 | 0.999 / 0.901 / 0.948 | 0.999 / 0.974 / 0.986 |
| LOCATION | 0.701 / 0.816 / 0.754 | 0.939 / 0.836 / 0.885 | 0.939 / 0.836 / 0.885 |

On the 9 types terredactal-ner and Presidio's defaults share, exact F1 is 0.983 against 0.778 (hard-negative false alarms 17 against 583);
on the 13 types shared with the AU configuration, 0.985 against 0.826 (35 against 619). The full tables are in `results-ner.md`.

### AU_ACN (Australian Company Number)

terredactal had no ACN recogniser in the first run (379 gold, 0 recall). It now has one: nine digits with the ASIC check digit,
reported only with a keyword (ACN, A.C.N., "company number", registration labels and their table-header and snake_case forms) in context.
Three hand-written sets (`acndev/`, `acnset/`, `acnset2/`; `build_acnset.py` regenerates the corpora from the sentence files):

| set | role | gold | terredactal P / R / F1 | Presidio-au P / R / F1 |
|---|---|---|---|---|
| `acnset2/`, rule `3f70d03`, frozen before the set was written | held-out, run once (2026-11-13) | 50 | 1.000 / 0.860 / 0.925 | 0.634 / 0.900 / 0.744 |
| `acnset/`, rule `3f70d03` | contaminated: its error list was read while tuning (2026-11-13) | 55 | 1.000 / 0.964 / 0.981 | 0.658 / 0.873 / 0.750 |
| `acnset2/`, current rule | re-run 2026-12-15 | 50 | 1.000 / 0.960 / 0.980 | 0.634 / 0.900 / 0.744 |
| `acndev/`, current rule | tuning set; re-run 2026-12-15 | 53 | 1.000 / 1.000 / 1.000 | 0.700 / 0.925 / 0.797 |

The 2026-11-13 rows are in `results/acn/`; the rerun's in [`../rerun/2026-12-15/acn/`](../rerun/2026-12-15/acn/). The only clean number is the first row. Before any tuning the first rule (`4a82678`) had recall 0.655 on `acnset/`. Presidio's ACN
recogniser needs no keyword, so it finds more of the bare numbers and flags many more that are not ACNs (precision 0.63 to 0.66).
On the synthetic corpus terredactal now scores 1.000 / 1.000 / 1.000 on AU_ACN against Presidio-au's 0.969 / 1.000 / 0.984; there the
ACN always has a keyword, so that is the easy case.

### Public corpora (report-only, never tuned on)

CoNLL-2003 (PER/LOC), ai4privacy `pii-masking-300k` and `-400k`, Gretel `gretel-pii-masking-en-v1`, SPY, and TAB, converted by
`public_bench.py` with the label mapping written down in its docstring before any tool ran on them. Seeded samples; the data is not
committed (licences), and so are the per-document error lists (they print the corpora's text; `score_public.sh` writes them to the ignored `work/public_errors/`). `score_public.sh` scores every arm with the same scorer; it takes the directory holding `pub/sets/` and `pub/runs/` in `SETS_PARENT`. Full tables, per type, in `results/public/`.
Exact F1, PERSON / LOCATION, terredactal NER (with cues) against Presidio spaCy, on the whole sample:

| corpus (documents) | PERSON, terredactal | PERSON, Presidio | LOCATION, terredactal | LOCATION, Presidio |
|---|---|---|---|---|
| CoNLL-2003 (1,000) | 0.854 | 0.762 | 0.701 | 0.775 |
| Gretel (400) | 0.727 | 0.579 | 0.462 | 0.273 |
| ai4privacy 400k (400) | 0.667 | 0.404 | 0.373 | 0.252 |
| ai4privacy 300k (250) | 0.510 | 0.217 | 0.567 | 0.531 |
| TAB (4, long court documents) | 0.000 (relaxed 0.857) | 0.098 (relaxed 0.829) | 0.625 | 0.450 |

Reading the public-corpus rows:

- **Terredactal is behind on CoNLL LOCATION** (precision 0.63 against 0.71) and the layout cues cost PERSON precision on the ai4privacy
  sets (ai300 PERSON F1 0.527 before cues, 0.510 with; ai400 0.673, 0.667). On Gretel and CoNLL the cues change nothing or one span.
- On TAB the gold name spans include the title (`Mr` before a surname), which the other sets' convention excludes, so exact match is near
  zero for both tools; use the relaxed column. Four documents are not a sample.
- On SPY the gold marks only some of the e-mails, phone numbers and URLs in each document, so precision there is not interpretable
  (both tools raise about 100 e-mail predictions against 39 labelled); recall is. PERSON recall is 0.915 against 0.872.
- In `ai400` six of the seven labelled card numbers I checked fail the Luhn test, so the pattern tier does not report them, and
  it reports other long digit runs that do pass (IMEI-like numbers): CREDIT_CARD exact F1 0.087 for terredactal, 0.105 for Presidio, on 8 gold spans.
- The other types the corpora label (phone, e-mail, IP, SSN, card) are in the same files. On Gretel, terredactal's PHONE and US_SSN recall
  is 0.527 and 0.574 (Presidio-au: 0.689 and 0.574): it misses some formatted phone numbers (AU and UK layouts), and the corpus's `ssn`
  label includes UK National Insurance style values that no US SSN pattern accepts.
- Presidio's `transformers` arm is slow, so it was run on the first N documents of each sample only (CoNLL 200, Gretel 100, ai400 100,
  ai300 60, TAB 2, SPY 8); `results/public/*_first*` score all three arms on the same prefix. Do not compare those rows with the
  whole-sample rows. On those prefixes Presidio's transformers model has the higher PERSON recall on Gretel (0.902 against 0.756) and ai300 (0.538 against 0.487), and on the Gretel prefix also the higher exact F1 (0.712 against terredactal's 0.689); on the CoNLL, ai400, ai300 and SPY prefixes terredactal's exact PERSON F1 is higher (the TAB prefix is two documents, and exact match is meaningless there). The whole-sample table above compares terredactal with Presidio's spaCy arm only.

## What terredactal loses on

- **Speed and memory with the language-model tier on**: 7.6 documents a second and 1,187 MB against 180,758 documents a second and 11 MB for the patterns-only tier ("Speed and memory"). The patterns-only tier is the fast one.
- **LOCATION on news text**: on CoNLL-2003 terredactal's LOCATION precision is 0.628 against Presidio's 0.708 (F1 0.701 against 0.775).
  On the ai4privacy 300k sample its LOCATION recall is 0.462.
- **PERSON precision from the layout cues** on the ai4privacy samples (F1 down 0.017 and 0.006 against the same model without them).
- **Phone and SSN layouts on Gretel** (recall 0.527 and 0.574); on SPY the PHONE F1 is 0.219 against Presidio-au's 0.521.
- **AU_ACN needs a keyword**: held-out recall for the frozen rule was 0.860 (0.960 after a second round tuned on a set whose
  errors had been read, so not a clean figure). Presidio finds more of the bare numbers, at precision 0.63.
- **Medicare false positives**: the 18 AU_MEDICARE false positives are all 11-digit ABN-lookalike numbers that pass
  the Medicare check digit by chance (the 11-digit bare-run Medicare form is a detector design choice; left unchanged).
- **Ambiguity between 10-digit validators**: a bare 10-digit number that passes both the NHS and Medicare checks is
  resolved by context only now (NHS keyword). Without the keyword, the Medicare or phone reading wins.
- **Presidio's AU and default recognizers** are much noisier on this corpus (e.g. default PHONE precision 0.519, US_SSN
  precision 0.477): the headline reflects that configuration of Presidio; a comparison per use case needs Presidio configured for it.

## Not run

- **Presidio's `transformers` arm on the whole public samples**: too slow (see the speed table); run on prefixes only.
- **Presidio configured per use case** (score thresholds, deny-lists, custom recognizers): defaults only.
- **Real-text evaluation of the layout cues**: the cues were checked on two small hand-written sets of e-mail layouts and on public corpora, not on a sample of real mail.
- **Batched or multi-process Presidio**: one document per call, one process.

## Files

- `gen_corpus.py`: generator (`--self-test` checks the checksum and PRNG vectors).
- `corpus/corpus.jsonl`, `corpus/gold.jsonl`, `corpus/manifest.json`, `CHECKSUMS`: the generated corpus (about 2 MB, under the 5 MB limit).
- `run_presidio.py`: Presidio runner (arms `default`, `au`, `patterns`, `transformers`).
- `crates/pii-svc/examples/presidio_h2h.rs`: terredactal runner (arms `det`, `resonance`, `ner`).
- `inventory.py`, `inventory.json`: supported types per system.
- `score.py`: the single scorer. `resonance_score.py`: the type-agnostic scorer for the resonance web.
- `perf.py`, `rss_run.py`: timing summary and RSS wrapper.
- `reproduce.sh`: end-to-end run. `reproduce_ner.sh`: the NER, ACN and public-corpus runs. `score_public.sh`: scoring of the public corpora.
- `handset/`, `devset/`, `maildev/`, `mailset/`, `acndev/`, `acnset/`, `acnset2/`: the hand-written sets (sentence files, generated corpora, gold). `public_bench.py`: converter for the public corpora.
- `results/handset/`, `results/acn/`, `results/public/`, `results/findings/`: per-set reports (with error lists for the hand-written sets only) and the findings behind them.
- `results/results.md`, `results/results.json`, `results/perf.md`, `results/before_detector_fixes.md`, `results/raw/`: the 11 to 13 November outputs.
- [`../rerun/`](../rerun/): the rerun receipts; [`../README.md`](../README.md): the benchmark index.
