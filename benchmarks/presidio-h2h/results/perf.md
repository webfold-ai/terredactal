| tool | docs/s | MB/s (UTF-8) | sweeps | median sweep s | peak RSS MB (1 sweep, no output) | peak RSS MB (throughput run) | cold start s (median) | cold-start runs |
|---|---|---|---|---|---|---|---|---|
| Presidio, shipped defaults | 80 | 0.03 | 3 | 24.877 | 781 | 788 | 2.202 | 5 |
| Presidio, defaults + AU recognizers | 77 | 0.03 | 3 | 26.114 | 781 | 790 | 2.106 | 5 |
| Presidio, pattern recognizers only | 235 | 0.08 | 3 | 8.519 | 135 | 142 | 1.180 | 5 |
| terredactal, det arm (no NER) | 110,200 | 37.55 | 5 | 0.018 | 13 | 13 | 0.016 | 5 |
