| tool | docs timed | docs/s (wall) | docs per CPU-second | MB/s (UTF-8, wall) | sweeps | peak RSS MB | cold start s (median) | model load / init s | load avg before |
|---|---|---|---|---|---|---|---|---|---|
| Presidio, defaults + AU (spaCy en_core_web_lg), subset | 300 | 116.3 | 116.4 | 0.040 | 2 | 782 | 1.398 (3 runs) | 0.7 | 2.7 |
| Presidio, AU + transformers NER (stanford-deidentifier-base), subset | 300 | 5.7 | 5.7 | 0.002 | 2 | 1,545 | 3.741 (3 runs) | 0.9 | 2.0 |
| terredactal, NER on (patterns + GLiNER-PII), subset | 300 | 7.8 | 3.9 | 0.003 | 2 | 1,169 | 1.482 (3 runs) | 1.2 | 4.9 |
| terredactal, NER off (patterns only), subset | 300 | 168,951.1 | nan | 57.881 | 5 | 11 | 0.019 (5 runs) | 0.0 | 3.4 |
| Presidio, shipped defaults, whole corpus | 2,000 | 122.0 | 122.1 | 0.042 | 3 | 795 | 1.386 (5 runs) | 0.7 | 2.3 |
| Presidio, defaults + AU, whole corpus | 2,000 | 118.4 | 118.4 | 0.040 | 3 | 796 | 1.424 (5 runs) | 0.7 | 2.0 |
| Presidio, pattern recognizers only, whole corpus | 2,000 | 316.8 | 316.9 | 0.108 | 3 | 149 | 0.703 (5 runs) | 0.1 | 1.9 |
| terredactal, NER off (patterns only), whole corpus | 2,000 | 175,127.7 | 100,000.0 | 59.676 | 5 | 11 | 0.018 (5 runs) | 0.0 | 1.6 |
| terredactal, resonance web only, whole corpus | 2,000 | 1,566,349.8 | nan | 533.748 | 5 | 11 | 0.003 (5 runs) | 0.0 | 1.5 |
