#!/bin/bash
# Scores every arm on every public set into results/public/. Same scorer (handset_report.py) for all.
S=${SETS_PARENT:?directory that holds pub/sets/ and pub/runs/ (see README)}
cd "$(dirname "$0")"
declare -A T=([conll]=PERSON,LOCATION [gretel]=PERSON,LOCATION,EMAIL,PHONE,IP_ADDRESS,CREDIT_CARD,US_SSN [ai400]=PERSON,LOCATION,EMAIL,PHONE,CREDIT_CARD [ai300]=PERSON,LOCATION,EMAIL,PHONE,IP_ADDRESS [tab]=PERSON,LOCATION [spy]=PERSON,EMAIL,PHONE,URL)
declare -A N=([conll]=200 [gretel]=100 [ai400]=100 [ai300]=60 [tab]=2 [spy]=8)
O=results/public
E=work/public_errors   # error lists print whole documents of the corpora: never committed
mkdir -p $O $E
for s in conll gretel ai400 ai300 tab spy; do
  B="--set $S/pub/sets/$s --types ${T[$s]} --note public-corpus-sample --max-errors 0"
  python3 handset_report.py $B --findings $S/pub/runs/trc_$s.jsonl --label terredactal-ner-cues --out-md $O/${s}_terredactal_ner_cues.md --out-errors $E/${s}_terredactal_ner_cues_errors.txt >/dev/null
  python3 handset_report.py $B --findings $S/pub/runs/tred_$s.jsonl --label terredactal-ner-nocues --out-md $O/${s}_terredactal_ner_nocues.md --out-errors $E/${s}_terredactal_ner_nocues_errors.txt >/dev/null
  python3 handset_report.py $B --presidio work/findings/pub_${s}_presidio_au.findings.gz --label presidio-au --out-md $O/${s}_presidio_au.md --out-errors $E/${s}_presidio_au_errors.txt >/dev/null
  # first-N prefix (Presidio transformers arm was run on these only): all three arms on the same prefix
  python3 handset_report.py $B --first ${N[$s]} --findings $S/pub/runs/trc_$s.jsonl --label terredactal-ner-cues-first${N[$s]} --out-md $O/${s}_first${N[$s]}_terredactal_ner_cues.md --out-errors $E/${s}_first${N[$s]}_terredactal_ner_cues_errors.txt >/dev/null
  python3 handset_report.py $B --first ${N[$s]} --presidio work/findings/pub_${s}_presidio_au.findings.gz --label presidio-au-first${N[$s]} --out-md $O/${s}_first${N[$s]}_presidio_au.md --out-errors $E/${s}_first${N[$s]}_presidio_au_errors.txt >/dev/null
  python3 handset_report.py $B --first ${N[$s]} --presidio work/findings/pub_${s}_first${N[$s]}_presidio_transformers.findings.gz --label presidio-transformers-first${N[$s]} --out-md $O/${s}_first${N[$s]}_presidio_transformers.md --out-errors $E/${s}_first${N[$s]}_presidio_transformers_errors.txt >/dev/null
done
