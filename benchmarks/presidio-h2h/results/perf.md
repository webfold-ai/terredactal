| tool | docs timed | docs/s (wall) | docs per CPU-second | MB/s (UTF-8, wall) | sweeps | peak RSS MB | cold start s (median) | model load / init s | load avg before |
|---|---|---|---|---|---|---|---|---|---|
| Presidio, defaults + AU (spaCy en_core_web_lg), subset | 300 | 52.4 | 59.2 | 0.018 | 2 | 1,043 | 7.722 (3 runs) | 15.7 | 7.8 |
| Presidio, AU + transformers NER (stanford-deidentifier-base), subset | 300 | 3.4 | 4.1 | 0.001 | 2 | 1,487 | 7.919 (3 runs) | 2.1 | 14.9 |
| terredactal, NER on (patterns + GLiNER-PII), subset | 300 | 1.9 | 2.1 | 0.001 | 2 | 1,167 | 3.014 (3 runs) | 2.8 | 7.6 |
| terredactal, NER off (patterns only), subset | 300 | 111,989.4 | nan | 38.366 | 5 | 22 | 0.039 (5 runs) | 0.0 | 8.4 |
| Presidio, shipped defaults, whole corpus | 2,000 | 80.4 | nan | 0.027 | 3 | 781 | 2.202 (5 runs) | 1.2 | - |
| Presidio, defaults + AU, whole corpus | 2,000 | 76.6 | nan | 0.026 | 3 | 781 | 2.106 (5 runs) | 1.4 | - |
| Presidio, pattern recognizers only, whole corpus | 2,000 | 234.8 | nan | 0.080 | 3 | 135 | 1.180 (5 runs) | 0.1 | - |
| terredactal, NER off (patterns only), whole corpus | 2,000 | 110,199.9 | nan | 37.552 | 5 | 13 | 0.016 (5 runs) | 0.0 | - |
