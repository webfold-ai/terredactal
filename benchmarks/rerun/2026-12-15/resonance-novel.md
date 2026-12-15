# resonance, prose corpus: Project Gutenberg 1342 (a public-domain novel): type-agnostic scores (2000 documents)

A gold span is found when a prediction covers at least half of it. A prediction is right when at least half of its characters lie inside gold spans (precision); the overlap column counts every prediction that touches a gold span.

Spans whose byte offsets fell inside a multi-byte character, rounded outward for scoring: 4 of 14,497.

| predictions | gold spans | gold found (recall) | predictions half inside gold (precision) | predictions touching gold (overlap precision) | F1 | hard-negative FP | redacted chars / gold chars |
|---|---|---|---|---|---|---|---|
| 14,497 | 10,398 | 4,249 (0.409) | 1,445 (0.100) | 4,719 (0.326) | 0.160 | 2,166 | 414,078 / 164,813 |

Hard-negative false positives by category: abn_lookalike_11_digits 116, card_lookalike_16_digits 122, git_sha 45, medicare_lookalike_10_digits 97, order_number 605, tfn_lookalike_9_digits 135, timestamp 713, uuid 125, version_string 208

## Recall per gold type

| type | gold | found | recall |
|---|---|---|---|
| AU_ABN | 481 | 186 | 0.387 |
| AU_ACN | 379 | 134 | 0.354 |
| AU_MEDICARE | 328 | 122 | 0.372 |
| AU_TFN | 352 | 120 | 0.341 |
| CREDIT_CARD | 462 | 263 | 0.569 |
| EMAIL | 1,573 | 719 | 0.457 |
| IBAN | 389 | 224 | 0.576 |
| IP_ADDRESS | 893 | 254 | 0.284 |
| LOCATION | 939 | 276 | 0.294 |
| PERSON | 2,773 | 1,265 | 0.456 |
| PHONE | 1,044 | 422 | 0.404 |
| URL | 519 | 173 | 0.333 |
| US_SSN | 266 | 91 | 0.342 |
