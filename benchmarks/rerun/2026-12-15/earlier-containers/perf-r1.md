| tool | docs timed | docs/s (wall) | docs per CPU-second | MB/s (UTF-8, wall) | sweeps | peak RSS MB | cold start s (median) | model load / init s | load avg before |
|---|---|---|---|---|---|---|---|---|---|
| Presidio, defaults + AU (spaCy en_core_web_lg), subset | 300 | 111.0 | 111.4 | 0.038 | 2 | 788 | 1.381 (3 runs) | 0.8 | 2.2 |
| Presidio, AU + transformers NER (stanford-deidentifier-base), subset | 300 | 5.6 | 5.6 | 0.002 | 2 | 1,540 | 3.817 (3 runs) | 1.0 | 2.7 |
| terredactal, NER on (patterns + GLiNER-PII), subset | 300 | 7.6 | 3.8 | 0.003 | 2 | 1,170 | 1.551 (3 runs) | 1.1 | 2.4 |
| terredactal, NER off (patterns only), subset | 300 | 172,179.0 | nan | 58.987 | 5 | 11 | 0.020 (5 runs) | 0.0 | 2.4 |
| Presidio, shipped defaults, whole corpus | 2,000 | 115.9 | 116.0 | 0.039 | 3 | 801 | 1.399 (5 runs) | 1.3 | 3.2 |
| Presidio, defaults + AU, whole corpus | 2,000 | 116.9 | 117.0 | 0.040 | 3 | 800 | 2.130 (5 runs) | 0.6 | 3.1 |
| Presidio, pattern recognizers only, whole corpus | 2,000 | 314.5 | 314.8 | 0.107 | 3 | 154 | 0.711 (5 runs) | 0.1 | 2.9 |
| terredactal, NER off (patterns only), whole corpus | 2,000 | 177,177.2 | 100,000.0 | 60.375 | 5 | 11 | 0.019 (5 runs) | 0.0 | 2.8 |
| terredactal, resonance web only, whole corpus | 2,000 | 146,000.9 | 200,000.0 | 49.751 | 5 | 12 | 0.021 (5 runs) | 0.0 | 3.1 |
