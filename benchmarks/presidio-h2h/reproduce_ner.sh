#!/bin/bash
# Reproduces the PERSON / LOCATION / AU_ACN results and the public-corpus runs added after the first head-to-head.
#   PRESIDIO_PY=/path/to/venv/bin/python NER_BIN=... DET_BIN=... bash benchmarks/presidio-h2h/reproduce_ner.sh
# PRESIDIO_PY needs presidio-analyzer, spaCy + en_core_web_lg, and (arm `transformers`) torch + transformers with
# StanfordAIMI/stanford-deidentifier-base in HF_HOME and HF_HUB_OFFLINE=1. The terredactal NER arm needs the
# knowledgator/gliner-pii-base-v1.0 model in HF_HOME. PUBLIC_DATA=<dir> (layout in public_bench.py) adds the public corpora
# and needs pyarrow and faker in PUBLIC_PY (default python3). Runs one measurement at a time.
# NER_BIN / DET_BIN: the `presidio_h2h` example built with / without the `ner` feature (see reproduce.sh).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
cd "$HERE"
PY="${PRESIDIO_PY:?set PRESIDIO_PY}"
NER_BIN="${NER_BIN:?set NER_BIN}"
DET_BIN="${DET_BIN:?set DET_BIN}"
F="${FINDINGS:-$HERE/work/findings}"
mkdir -p "$F" results/handset results/acn results/public work/public_errors
export PII_NER_THREADS="${PII_NER_THREADS:-2}"

# the sets are generated from their sentence files; the committed copies must be identical
python3 build_handset.py --out /tmp/handset_check >/dev/null && diff -q handset/corpus.jsonl /tmp/handset_check/corpus.jsonl
python3 build_acnset.py --out acnset >/dev/null
python3 build_acnset.py --src acnset2/sentences.txt --out acnset2 --seed 20261114 >/dev/null
python3 build_acnset.py --src acndev/sentences.txt --out acndev --seed 20261113 >/dev/null
git diff --quiet -- acnset acnset2 acndev

# PERSON / LOCATION: hand-written held-out set (handset/) and dev set (devset/), terredactal NER and two Presidio arms
for set in handset devset; do
  pre=$([ $set = handset ] && echo heldout || echo dev)
  "$NER_BIN" --corpus $set/corpus.jsonl --arm ner --sweeps 0 --out "$F/${set}_terredactal_ner.jsonl" >/dev/null
  python3 handset_report.py --set $set --findings "$F/${set}_terredactal_ner.jsonl" --label terredactal-ner \
    --out-md results/handset/${pre}_terredactal_ner.md --out-errors results/handset/${pre}_terredactal_ner_errors.txt >/dev/null
  for arm in au transformers; do
    "$PY" -I run_presidio.py --corpus $set/corpus.jsonl --arm $arm --sweeps 1 --out "$F/${set}_presidio_$arm.findings.gz" >/dev/null
    python3 handset_report.py --set $set --presidio "$F/${set}_presidio_$arm.findings.gz" --label presidio-$arm \
      --out-md results/handset/${pre}_presidio_$( [ $arm = au ] && echo au || echo transformers ).md \
      --out-errors results/handset/${pre}_presidio_${arm}_errors.txt >/dev/null
  done
done

# AU_ACN: three hand-written sets (acndev = tuning, acnset / acnset2 = held-out) and the synthetic corpus
for set in acnset acnset2 acndev; do
  "$DET_BIN" --corpus $set/corpus.jsonl --arm det --sweeps 0 --out "$F/${set}_terredactal.jsonl" >/dev/null
  python3 handset_report.py --set $set --types AU_ACN --findings "$F/${set}_terredactal.jsonl" --label terredactal \
    --out-md results/acn/${set}_terredactal.md --out-errors results/acn/${set}_terredactal_errors.txt >/dev/null
  "$PY" -I run_presidio.py --corpus $set/corpus.jsonl --arm au --sweeps 1 --out "$F/${set}_presidio_au.findings.gz" >/dev/null
  python3 handset_report.py --set $set --types AU_ACN --presidio "$F/${set}_presidio_au.findings.gz" --label presidio-au \
    --out-md results/acn/${set}_presidio_au.md --out-errors results/acn/${set}_presidio_au_errors.txt >/dev/null
done

# public corpora (report-only; never tuned on)
if [ -n "${PUBLIC_DATA:-}" ]; then
  SETS="${PUBLIC_SETS:-$HERE/work/public_sets}"
  "${PUBLIC_PY:-python3}" -I public_bench.py --data "$PUBLIC_DATA" --out "$SETS"
  declare -A TYPES=([conll]=PERSON,LOCATION [gretel]=PERSON,LOCATION,EMAIL,PHONE,IP_ADDRESS,CREDIT_CARD,US_SSN
    [ai400]=PERSON,LOCATION,EMAIL,PHONE,CREDIT_CARD [ai300]=PERSON,LOCATION,EMAIL,PHONE,IP_ADDRESS [tab]=PERSON,LOCATION
    [spy]=PERSON,EMAIL,PHONE,URL)
  for s in conll gretel ai400 ai300 tab spy; do
    "$NER_BIN" --corpus $SETS/$s/corpus.jsonl --arm ner --sweeps 0 --out "$F/pub_${s}_terredactal_ner.jsonl" >/dev/null
    python3 handset_report.py --set $SETS/$s --types ${TYPES[$s]} --findings "$F/pub_${s}_terredactal_ner.jsonl" --label terredactal-ner \
      --note "public corpus sample (public_bench.py)" --max-errors 100 \
      --out-md results/public/${s}_terredactal_ner.md --out-errors work/public_errors/${s}_terredactal_ner_errors.txt >/dev/null
    for arm in au transformers; do
      "$PY" -I run_presidio.py --corpus $SETS/$s/corpus.jsonl --arm $arm --sweeps 1 --out "$F/pub_${s}_presidio_$arm.findings.gz" >/dev/null
      python3 handset_report.py --set $SETS/$s --types ${TYPES[$s]} --presidio "$F/pub_${s}_presidio_$arm.findings.gz" --label presidio-$arm \
        --note "public corpus sample (public_bench.py)" --max-errors 100 \
        --out-md results/public/${s}_presidio_$arm.md --out-errors work/public_errors/${s}_presidio_${arm}_errors.txt >/dev/null
    done
  done
fi
echo "reproduce_ner.sh: done"
