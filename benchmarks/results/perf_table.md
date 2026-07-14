
## Performance & resource usage (median of trials; Python tools fewer/slower)

| tool | lang | throughput (MB/s) | rel. speed | latency (µs/doc) | peak RSS (MB) | cold start (ms) | runner bin (KB) |
|---|---|---|---|---|---|---|---|
| pii-svc | rust | 29.14 | 1.000x | 5.38 | 6.1 | 0.0 | 2081 |
| worka | rust | 11.31 | 0.388x | 13.87 | 7.2 | 8.2 | 2079 |
| cloakrs | rust | 6.80 | 0.233x | 23.06 | 8.1 | 0.0 | 2489 |
| datafog | python | 1.17 | 0.040x | 134.29 | 32.9 | 167.5 | n/a (py) |
| presidio | python | 0.01 | 0.000x | 17005.10 | 784.6 | 3382.6 | n/a (py) |
