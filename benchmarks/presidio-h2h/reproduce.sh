#!/bin/bash
# Reproduces every number in README.md. Run from anywhere:
#   PRESIDIO_PY=/path/to/venv/bin/python bash benchmarks/presidio-h2h/reproduce.sh
# Needs: presidio-analyzer, presidio-anonymizer, tldextract, spaCy and en_core_web_lg in PRESIDIO_PY;
# cargo with the workspace's locked dependencies. Runs one measurement at a time; nothing else should
# load the machine while it runs.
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
B="$TARGET/release/examples/presidio_h2h"
C="$HERE/corpus/corpus.jsonl"

"$PY" -I inventory.py --out inventory.json > /dev/null

# throughput runs: in-process sweeps, findings written once (presidio 3 sweeps, terredactal 5)
for arm in default au patterns; do
  python3 rss_run.py "$PY" -I run_presidio.py --corpus "$C" --arm "$arm" --sweeps 3 \
    --out "$FINDINGS/presidio_$arm.findings.gz" > "$RAW/presidio_$arm.stats" 2> "$RAW/presidio_$arm.time"
done
python3 rss_run.py "$B" --corpus "$C" --arm det --sweeps 5 \
  --out "$FINDINGS/terredactal_det.findings.jsonl" > "$RAW/terredactal_det.stats" 2> "$RAW/terredactal_det.time"

# dedicated peak-RSS runs (one sweep, no output) and five cold-start runs per tool
for arm in default au patterns; do
  python3 rss_run.py "$PY" -I run_presidio.py --corpus "$C" --arm "$arm" --sweeps 1 \
    > /dev/null 2> "$RAW/rss_presidio_$arm.err"
  for i in 1 2 3 4 5; do
    python3 rss_run.py "$PY" -I run_presidio.py --corpus "$C" --arm "$arm" --first-only \
      > /dev/null 2> "$RAW/first_presidio_${arm}_$i.err"
  done
done
python3 rss_run.py "$B" --corpus "$C" --arm det --sweeps 1 > /dev/null 2> "$RAW/rss_terredactal_det.err"
for i in 1 2 3 4 5; do
  python3 rss_run.py "$B" --corpus "$C" --arm det --first-only > /dev/null 2> "$RAW/first_terredactal_det_$i.err"
done

# the same scorer for every system
python3 score.py --gold corpus/gold.jsonl --corpus "$C" --inventory inventory.json \
  --run presidio-default=presidio:"$FINDINGS/presidio_default.findings.gz" \
  --run presidio-au=presidio:"$FINDINGS/presidio_au.findings.gz" \
  --run presidio-patterns=presidio:"$FINDINGS/presidio_patterns.findings.gz" \
  --run terredactal-det=terredactal:"$FINDINGS/terredactal_det.findings.jsonl" \
  --pair presidio-default:terredactal-det --pair presidio-au:terredactal-det \
  --pair presidio-patterns:terredactal-det \
  --out-md results/results.md --out-json results/results.json > /dev/null
python3 perf.py "$RAW" > results/perf.md
echo "reproduce.sh: done"
