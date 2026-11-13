#!/bin/bash
# Speed and memory on the first 300 documents, NER on and off, Presidio spaCy and transformers arms, same session.
# Usage: PRESIDIO_PY=... NER_BIN=... HF_HOME=<cache with the GLiNER and stanford-deidentifier models> bash perf_subset.sh   (then: python3 perf.py results/raw > results/perf.md)
# The transformers arm is run with torch limited to one thread (see README: on an oversubscribed machine the default spun without progress).
set -euo pipefail
cd "$(dirname "$0")"
PY="${PRESIDIO_PY:?}"; N="${NER_BIN:?}"; RAW=results/raw; mkdir -p $RAW
C=$(mktemp); head -n 300 corpus/corpus.jsonl > "$C"
export PII_NER_THREADS="${PII_NER_THREADS:-2}"
python3 rss_run.py "$N" --corpus "$C" --arm det --sweeps 5 > $RAW/terredactal_det_subset.stats 2> $RAW/terredactal_det_subset.time
python3 rss_run.py "$N" --corpus "$C" --arm ner --sweeps 2 > $RAW/terredactal_ner_subset.stats 2> $RAW/terredactal_ner_subset.time
python3 rss_run.py "$N" --corpus "$C" --arm ner --sweeps 1 > /dev/null 2> $RAW/rss_terredactal_ner_subset.err
python3 rss_run.py "$N" --corpus "$C" --arm det --sweeps 1 > /dev/null 2> $RAW/rss_terredactal_det_subset.err
for i in 1 2 3; do python3 rss_run.py "$N" --corpus "$C" --arm ner --first-only > /dev/null 2> $RAW/first_sub_terredactal_ner_$i.err; done
for i in 1 2 3 4 5; do python3 rss_run.py "$N" --corpus "$C" --arm det --first-only > /dev/null 2> $RAW/first_sub_terredactal_det_$i.err; done
export HF_HUB_OFFLINE=1
for arm in au transformers; do
  if [ $arm = transformers ]; then export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 TOKENIZERS_PARALLELISM=false; fi
  python3 rss_run.py "$PY" -I run_presidio.py --corpus "$C" --arm $arm --sweeps 2 > $RAW/presidio_${arm}_subset.stats 2> $RAW/presidio_${arm}_subset.time
  python3 rss_run.py "$PY" -I run_presidio.py --corpus "$C" --arm $arm --sweeps 1 > /dev/null 2> $RAW/rss_presidio_${arm}_subset.err
  for i in 1 2 3; do python3 rss_run.py "$PY" -I run_presidio.py --corpus "$C" --arm $arm --first-only > /dev/null 2> $RAW/first_sub_presidio_${arm}_$i.err; done
done
