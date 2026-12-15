| tool | docs timed | docs/s (wall) | docs per CPU-second | MB/s (UTF-8, wall) | sweeps | peak RSS MB | cold start s (median) | model load / init s | load avg before |
|---|---|---|---|---|---|---|---|---|---|
| Presidio, defaults + AU (spaCy en_core_web_lg), subset | 300 | 110.4 | 110.4 | 0.038 | 2 | 789 | 1.407 (3 runs) | 0.7 | 3.2 |
| Presidio, AU + transformers NER (stanford-deidentifier-base), subset | 300 | 5.6 | 5.6 | 0.002 | 2 | 1,605 | 3.748 (3 runs) | 0.8 | 1.8 |
| terredactal, NER on (patterns + GLiNER-PII), subset | 300 | 7.5 | 3.8 | 0.003 | 2 | 1,188 | 1.601 (3 runs) | 1.2 | 3.2 |
| terredactal, NER off (patterns only), subset | 300 | 106,359.1 | nan | 36.438 | 5 | 11 | 0.019 (5 runs) | 0.0 | 2.9 |
| Presidio, shipped defaults, whole corpus | 2,000 | 109.8 | 109.8 | 0.037 | 3 | 802 | 1.507 (5 runs) | 0.7 | 2.3 |
| Presidio, defaults + AU, whole corpus | 2,000 | 102.8 | 102.8 | 0.035 | 3 | 802 | 1.549 (5 runs) | 0.8 | 2.0 |
| Presidio, pattern recognizers only, whole corpus | 2,000 | 288.1 | 288.2 | 0.098 | 3 | 155 | 0.781 (5 runs) | 0.1 | 2.1 |
| terredactal, NER off (patterns only), whole corpus | 2,000 | 161,643.2 | 200,000.0 | 55.081 | 5 | 11 | 0.012 (5 runs) | 0.0 | 2.0 |
| terredactal, resonance web only, whole corpus | 2,000 | 1,524,525.0 | nan | 519.496 | 5 | 11 | 0.003 (5 runs) | 0.0 | 2.3 |
| terredactal, resonance web only, prose corpus = a public-domain novel, whole corpus | 2,000 | 746,389.8 | nan | 254.339 | 5 | 12 | 0.008 (5 runs) | 0.0 | 2.3 |
