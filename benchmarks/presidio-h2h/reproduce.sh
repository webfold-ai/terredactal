#!/bin/bash
# Reproduces every number in README.md. Run from anywhere:
#   PRESIDIO_PY=/path/to/venv/bin/python bash benchmarks/presidio-h2h/reproduce.sh
# Needs: presidio-analyzer, presidio-anonymizer, tldextract, spaCy and en_core_web_lg in PRESIDIO_PY;
# cargo with the workspace's locked dependencies. Runs one measurement at a time; nothing else should
# load the machine while it runs.
#
# The NER tier (GLiNER, `ner` feature) is run when its model can be loaded: the default model is
# knowledgator/gliner-pii-base-v1.0, fetched from the Hugging Face Hub into $HF_HOME/hub (about 660 MB;
# set HF_HOME, and ORT_LIB_LOCATION if the ONNX Runtime library is not downloadable). Set NER=0 to skip it.
# The NER throughput is timed on the first NER_TIMING_DOCS documents (default 300) because the model
# runs at a few documents a second; its findings are produced over the whole corpus.
#
# PRESIDIO_FINDINGS_ONLY=1 skips the Presidio runs and reuses the findings already in work/findings (for a
# machine with no spaCy), then the Presidio rows are those of the earlier run.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
PY="${PRESIDIO_PY:-python3}"
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
FINDINGS="${FINDINGS:-$HERE/work/findings}"
RAW="$HERE/results/raw"
mkdir -p "$FINDINGS" "$RAW" "$HERE/results"
cd "$HERE"

python3 gen_corpus.py --self-test
python3 gen_corpus.py --out corpus > /dev/null
sha256sum -c CHECKSUMS

(cd "$ROOT" && CARGO_TARGET_DIR="$TARGET" cargo build --release --locked -p pii-svc --no-default-features --example presidio_h2h)
B="$TARGET/release/examples/presidio_h2h_det"
cp "$TARGET/release/examples/presidio_h2h" "$B"
C="$HERE/corpus/corpus.jsonl"
NER="${NER:-1}"
NER_TIMING_DOCS="${NER_TIMING_DOCS:-300}"
PRESIDIO_FINDINGS_ONLY="${PRESIDIO_FINDINGS_ONLY:-0}"

if [ "$PRESIDIO_FINDINGS_ONLY" = 1 ]; then
  python3 inventory.py --out inventory.json --terredactal-only > /dev/null
else
  "$PY" -I inventory.py --out inventory.json > /dev/null
fi

# throughput runs: in-process sweeps, findings written once (presidio 3 sweeps, terredactal 5)
if [ "$PRESIDIO_FINDINGS_ONLY" != 1 ]; then
  for arm in default au patterns; do
    python3 rss_run.py "$PY" -I run_presidio.py --corpus "$C" --arm "$arm" --sweeps 3 \
      --out "$FINDINGS/presidio_$arm.findings.gz" > "$RAW/presidio_$arm.stats" 2> "$RAW/presidio_$arm.time"
  done
fi
python3 rss_run.py "$B" --corpus "$C" --arm det --sweeps 5 \
  --out "$FINDINGS/terredactal_det.findings.jsonl" > "$RAW/terredactal_det.stats" 2> "$RAW/terredactal_det.time"

# dedicated peak-RSS runs (one sweep, no output) and five cold-start runs per tool
if [ "$PRESIDIO_FINDINGS_ONLY" != 1 ]; then
  for arm in default au patterns; do
    python3 rss_run.py "$PY" -I run_presidio.py --corpus "$C" --arm "$arm" --sweeps 1 \
      > /dev/null 2> "$RAW/rss_presidio_$arm.err"
    for i in 1 2 3 4 5; do
      python3 rss_run.py "$PY" -I run_presidio.py --corpus "$C" --arm "$arm" --first-only \
        > /dev/null 2> "$RAW/first_presidio_${arm}_$i.err"
    done
  done
fi
python3 rss_run.py "$B" --corpus "$C" --arm det --sweeps 1 > /dev/null 2> "$RAW/rss_terredactal_det.err"
for i in 1 2 3 4 5; do
  python3 rss_run.py "$B" --corpus "$C" --arm det --first-only > /dev/null 2> "$RAW/first_terredactal_det_$i.err"
done

# the AU_ACN context rules, measured on the corpus and on a stress corpus (see acn_rule_probe.py)
python3 acn_rule_probe.py --write-stress "$FINDINGS/corpus_acn_stress.jsonl" > results/acn_rules.md
"$B" --corpus "$FINDINGS/corpus_acn_stress.jsonl" --arm det --out "$FINDINGS/acn_stress.findings.jsonl" --sweeps 0 > /dev/null
python3 acn_rule_probe.py --check-stress "$FINDINGS/acn_stress.findings.jsonl" | grep "^Rust recogniser" >> results/acn_rules.md

NER_RUN=""
NER_SCORE=""
NER_PAIR=""
if [ "$NER" = 1 ]; then
  (cd "$ROOT" && CARGO_TARGET_DIR="$TARGET" cargo build --release --locked -p pii-svc --example presidio_h2h)
  N="$TARGET/release/examples/presidio_h2h_ner"
  cp "$TARGET/release/examples/presidio_h2h" "$N"
  if python3 rss_run.py "$N" --corpus "$C" --arm ner --first-only > /dev/null 2> "$RAW/first_terredactal_ner_1.err"; then
    # findings over the whole corpus (one pass; no timed sweeps), then the timing run on a subset
    python3 rss_run.py "$N" --corpus "$C" --arm ner --sweeps 0 \
      --out "$FINDINGS/terredactal_ner.findings.jsonl" > "$RAW/terredactal_ner_full.stats" 2> "$RAW/terredactal_ner_full.time"
    head -n "$NER_TIMING_DOCS" "$C" > "$FINDINGS/corpus_subset.jsonl"
    python3 rss_run.py "$N" --corpus "$FINDINGS/corpus_subset.jsonl" --arm ner --sweeps 2 \
      > "$RAW/terredactal_ner.stats" 2> "$RAW/terredactal_ner.time"
    python3 rss_run.py "$B" --corpus "$FINDINGS/corpus_subset.jsonl" --arm det --sweeps 5 \
      > "$RAW/terredactal_det_subset.stats" 2> "$RAW/terredactal_det_subset.time"
    for i in 2 3; do
      python3 rss_run.py "$N" --corpus "$C" --arm ner --first-only > /dev/null 2> "$RAW/first_terredactal_ner_$i.err"
    done
    # the hand-written PERSON / LOCATION set
    python3 build_handset.py --out handset
    "$N" --corpus handset/corpus.jsonl --arm ner --sweeps 0 --out "$FINDINGS/handset_ner.findings.jsonl" > /dev/null
    python3 handset_report.py --findings "$FINDINGS/handset_ner.findings.jsonl" --label terredactal-ner \
      --out-md results/handset.md --out-errors results/handset_errors.txt > /dev/null
    NER_RUN="--run terredactal-ner=terredactal:$FINDINGS/terredactal_ner.findings.jsonl"
    NER_PAIR="--pair presidio-au:terredactal-ner --pair presidio-default:terredactal-ner"
    # the same arm from the commit before the PERSON layout cues (99ba617^), when its findings file is present
    if [ -f "$FINDINGS/terredactal_ner_nocue.findings.jsonl" ]; then
      NER_RUN="$NER_RUN --run terredactal-ner-before-cues=terredactal:$FINDINGS/terredactal_ner_nocue.findings.jsonl"
      NER_PAIR="$NER_PAIR --pair presidio-au:terredactal-ner-before-cues"
    fi
  else
    echo "reproduce.sh: the NER arm could not start (no model / no ONNX runtime); NER rows skipped" >&2
  fi
fi

# the same scorer for every system
python3 score.py --gold corpus/gold.jsonl --corpus "$C" --inventory inventory.json \
  --run presidio-default=presidio:"$FINDINGS/presidio_default.findings.gz" \
  --run presidio-au=presidio:"$FINDINGS/presidio_au.findings.gz" \
  --run presidio-patterns=presidio:"$FINDINGS/presidio_patterns.findings.gz" \
  --run terredactal-det=terredactal:"$FINDINGS/terredactal_det.findings.jsonl" \
  $NER_RUN \
  --pair presidio-default:terredactal-det --pair presidio-au:terredactal-det \
  --pair presidio-patterns:terredactal-det $NER_PAIR \
  --out-md results/results.md --out-json results/results.json > /dev/null
python3 perf.py "$RAW" > results/perf.md
echo "reproduce.sh: done"
