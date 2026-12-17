| tool | docs timed | docs/s (wall) | docs per CPU-second | MB/s (UTF-8, wall) | sweeps | peak RSS MB | cold start s (median) | model load / init s | load avg before |
|---|---|---|---|---|---|---|---|---|---|
| Presidio, defaults + AU (spaCy en_core_web_lg), subset | 300 | 112.2 | 112.6 | 0.038 | 2 | 779 | 1.435 (3 runs) | 0.9 | 2.7 |
| Presidio, AU + transformers NER (stanford-deidentifier-base), subset | 300 | 5.6 | 5.6 | 0.002 | 2 | 1,552 | 4.768 (3 runs) | 0.9 | 2.0 |
| terredactal, NER on (patterns + GLiNER-PII), subset | 300 | 7.6 | 3.8 | 0.003 | 2 | 1,187 | 1.447 (3 runs) | 1.1 | 2.8 |
| terredactal, NER off (patterns only), subset | 300 | 107,162.0 | 30,000.0 | 36.713 | 5 | 11 | 0.012 (5 runs) | 0.0 | 3.3 |
| Presidio, shipped defaults, whole corpus | 2,000 | 120.6 | 120.7 | 0.041 | 3 | 801 | 1.399 (5 runs) | 0.7 | 2.2 |
| Presidio, defaults + AU, whole corpus | 2,000 | 117.7 | 117.9 | 0.040 | 3 | 802 | 1.375 (5 runs) | 0.6 | 1.7 |
| Presidio, pattern recognizers only, whole corpus | 2,000 | 316.7 | 317.1 | 0.108 | 3 | 156 | 0.720 (5 runs) | 0.1 | 1.5 |
| terredactal, NER off (patterns only), whole corpus | 2,000 | 180,758.0 | 200,000.0 | 61.595 | 5 | 11 | 0.011 (5 runs) | 0.0 | 1.4 |
| terredactal, resonance web only, whole corpus | 2,000 | 1,303,220.3 | 200,000.0 | 444.084 | 5 | 11 | 0.002 (5 runs) | 0.0 | 1.6 |
| terredactal, resonance web only, prose corpus = a public-domain novel, whole corpus | 2,000 | 885,587.8 | nan | 301.772 | 5 | 12 | 0.006 (5 runs) | 0.0 | 1.6 |
