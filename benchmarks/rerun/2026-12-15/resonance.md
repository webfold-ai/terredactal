# resonance: type-agnostic scores (2000 documents)

A gold span is found when a prediction covers at least half of it. A prediction is right when at least half of its characters lie inside gold spans (precision); the overlap column counts every prediction that touches a gold span.

Spans whose byte offsets fell inside a multi-byte character, rounded outward for scoring: 0 of 4,591.

| predictions | gold spans | gold found (recall) | predictions half inside gold (precision) | predictions touching gold (overlap precision) | F1 | hard-negative FP | redacted chars / gold chars |
|---|---|---|---|---|---|---|---|
| 4,591 | 10,398 | 2,992 (0.288) | 209 (0.046) | 2,996 (0.653) | 0.079 | 1,601 | 453,612 / 164,813 |

Hard-negative false positives by category: abn_lookalike_11_digits 111, card_lookalike_16_digits 85, git_sha 22, medicare_lookalike_10_digits 69, order_number 527, tfn_lookalike_9_digits 84, timestamp 518, uuid 80, version_string 105

## Recall per gold type

| type | gold | found | recall |
|---|---|---|---|
| AU_ABN | 481 | 97 | 0.202 |
| AU_ACN | 379 | 74 | 0.195 |
| AU_MEDICARE | 328 | 71 | 0.216 |
| AU_TFN | 352 | 52 | 0.148 |
| CREDIT_CARD | 462 | 156 | 0.338 |
| EMAIL | 1,573 | 761 | 0.484 |
| IBAN | 389 | 174 | 0.447 |
| IP_ADDRESS | 893 | 115 | 0.129 |
| LOCATION | 939 | 131 | 0.140 |
| PERSON | 2,773 | 767 | 0.277 |
| PHONE | 1,044 | 236 | 0.226 |
| URL | 519 | 308 | 0.593 |
| US_SSN | 266 | 50 | 0.188 |
