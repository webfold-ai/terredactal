| tool | docs timed | docs/s (wall) | docs per CPU-second | MB/s (UTF-8, wall) | sweeps | peak RSS MB | cold start s (median) | model load / init s | load avg before |
|---|---|---|---|---|---|---|---|---|---|
| Presidio, defaults + AU (spaCy en_core_web_lg), subset | 300 | 113.6 | 113.7 | 0.039 | 2 | 789 | 1.367 (3 runs) | 0.7 | 3.9 |
| Presidio, AU + transformers NER (stanford-deidentifier-base), subset | 300 | 5.4 | 5.4 | 0.002 | 2 | 1,573 | 3.860 (3 runs) | 0.8 | 2.3 |
| terredactal, NER on (patterns + GLiNER-PII), subset | 300 | 8.1 | 4.0 | 0.003 | 2 | 1,210 | 1.398 (3 runs) | 1.1 | 2.8 |
| terredactal, NER off (patterns only), subset | 300 | 176,606.8 | nan | 60.504 | 5 | 11 | 0.011 (5 runs) | 0.0 | 5.0 |
| Presidio, shipped defaults, whole corpus | 2,000 | 119.7 | 120.0 | 0.041 | 3 | 801 | 1.436 (5 runs) | 0.7 | 2.2 |
| Presidio, defaults + AU, whole corpus | 2,000 | 117.3 | 117.3 | 0.040 | 3 | 802 | 1.422 (5 runs) | 0.6 | 1.8 |
| Presidio, pattern recognizers only, whole corpus | 2,000 | 308.9 | 309.1 | 0.105 | 3 | 156 | 0.733 (5 runs) | 0.1 | 1.5 |
| terredactal, NER off (patterns only), whole corpus | 2,000 | 173,964.8 | 200,000.0 | 59.280 | 5 | 11 | 0.012 (5 runs) | 0.0 | 1.8 |
| terredactal, resonance web only, whole corpus | 2,000 | 1,400,812.3 | nan | 477.339 | 5 | 11 | 0.002 (5 runs) | 0.0 | 2.6 |
| terredactal, resonance web only, prose corpus = a public-domain novel, whole corpus | 2,000 | 852,541.1 | nan | 290.511 | 5 | 12 | 0.007 (5 runs) | 0.0 | 2.6 |
