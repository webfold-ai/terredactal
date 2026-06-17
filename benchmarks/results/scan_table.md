
## Secret scanning — pii-svc scan vs trufflehog vs rusty-hog

_Corpus: 30 files / 600 lines / 98 KB, 177 lines carry a planted credential._

| scanner | scan time (ms) | steady MB/s | peak RSS (MB) | recall | precision | TP | FP | FN |
|---|---|---|---|---|---|---|---|---|
| pii-svc scan | 21 | 15.010 | 8.6 | 0.921 | 1.000 | 163 | 0 | 14 |
| trufflehog | 2360 | 0.760 | 180.6 | 0.107 | 1.000 | 19 | 0 | 158 |
| rusty-hog (duroc) | 116 | 6.410 | 23.0 | 0.395 | 1.000 | 70 | 0 | 107 |
