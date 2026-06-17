
## Performance & resource usage (median of trials; Python tools fewer/slower)

| tool | lang | throughput (MB/s) | rel. speed | latency (µs/doc) | peak RSS (MB) | cold start (ms) | runner bin (KB) |
|---|---|---|---|---|---|---|---|
| pii-svc | rust | 33.12 | 1.000x | 4.79 | 5.9 | 0.0 | 2076 |
| worka | rust | 11.30 | 0.341x | 14.05 | 7.1 | 8.4 | 2079 |
| cloakrs | rust | 6.81 | 0.206x | 23.30 | 8.0 | 0.0 | 2489 |
| datafog | python | 1.20 | 0.036x | 132.60 | 32.9 | 160.2 | n/a (py) |
| presidio | python | 0.01 | 0.000x | 16195.59 | 784.7 | 3372.9 | n/a (py) |
