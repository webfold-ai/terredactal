| tool | docs timed | docs/s (wall) | docs per CPU-second | MB/s (UTF-8, wall) | sweeps | peak RSS MB | cold start s (median) | model load / init s | load avg before |
|---|---|---|---|---|---|---|---|---|---|
| Presidio, defaults + AU (spaCy en_core_web_lg), subset | 300 | 112.6 | 112.9 | 0.039 | 2 | 789 | 1.436 (3 runs) | 0.7 | 2.6 |
| Presidio, AU + transformers NER (stanford-deidentifier-base), subset | 300 | 5.5 | 5.6 | 0.002 | 2 | 1,597 | 3.875 (3 runs) | 0.9 | 2.1 |
| terredactal, NER on (patterns + GLiNER-PII), subset | 300 | 7.9 | 3.9 | 0.003 | 2 | 1,178 | 1.436 (3 runs) | 1.2 | 2.9 |
| terredactal, NER off (patterns only), subset | 300 | 170,805.7 | nan | 58.516 | 5 | 11 | 0.012 (5 runs) | 0.0 | 3.0 |
| Presidio, shipped defaults, whole corpus | 2,000 | 121.9 | 122.0 | 0.042 | 3 | 801 | 1.426 (5 runs) | 0.6 | 1.8 |
| Presidio, defaults + AU, whole corpus | 2,000 | 116.8 | 116.8 | 0.040 | 3 | 802 | 1.448 (5 runs) | 0.7 | 1.6 |
| Presidio, pattern recognizers only, whole corpus | 2,000 | 320.9 | 321.0 | 0.109 | 3 | 155 | 0.713 (5 runs) | 0.1 | 1.4 |
| terredactal, NER off (patterns only), whole corpus | 2,000 | 180,525.7 | 200,000.0 | 61.516 | 5 | 11 | 0.011 (5 runs) | 0.0 | 1.4 |
| terredactal, resonance web only, whole corpus | 2,000 | 1,560,645.5 | 200,000.0 | 531.804 | 5 | 11 | 0.002 (5 runs) | 0.0 | 1.3 |
| terredactal, resonance web only, prose corpus = a public-domain novel, whole corpus | 2,000 | 848,214.9 | nan | 289.037 | 5 | 12 | 0.006 (5 runs) | 0.0 | 1.2 |
