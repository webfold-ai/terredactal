
## Headline — universal-4 (EMAIL, PHONE, CREDIT_CARD, IP_ADDRESS), micro-averaged

| tool | precision | recall | F1 | overall precision | true FPs | type-confusions |
|---|---|---|---|---|---|---|
| pii-svc | 0.980 | 0.996 | 0.988 | 0.989 | 17 | 1 |
| worka | 0.618 | 0.996 | 0.763 | 0.629 | 625 | 384 |
| cloakrs | 1.000 | 0.876 | 0.934 | 1.000 | 0 | 43 |
| datafog | 0.746 | 0.869 | 0.803 | 0.747 | 291 | 193 |
| presidio | 0.867 | 0.974 | 0.917 | 0.586 | 876 | 1252 |

## Per-family RECALL (over the families planted in the corpus)

| family | pii-svc | worka | cloakrs | datafog | presidio |
|---|---|---|---|---|---|
| ADDRESS *(NER)* | 0.000 | 0.000 | 1.000 | 0.000 | 0.000 |
| AU_ABN | 1.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| AU_MEDICARE | 1.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| AU_TFN | 1.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| CREDENTIAL | 1.000 | 0.000 | 0.510 | 0.000 | 0.000 |
| CREDIT_CARD | 0.988 | 1.000 | 1.000 | 1.000 | 1.000 |
| EMAIL | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| IBAN | 0.977 | 0.000 | 0.977 | 0.000 | 0.430 |
| IP_ADDRESS | 0.995 | 1.000 | 0.771 | 0.743 | 1.000 |
| PERSON *(NER)* | 0.000 | 0.000 | 0.909 | 0.000 | 0.988 |
| PHONE | 1.000 | 0.987 | 0.758 | 0.758 | 0.903 |
| SSN | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| URL | 1.000 | 1.000 | 1.000 | 0.000 | 1.000 |

## Per-family PRECISION (over the families planted in the corpus)

| family | pii-svc | worka | cloakrs | datafog | presidio |
|---|---|---|---|---|---|
| ADDRESS |  —  |  —  | 1.000 |  —  |  —  |
| AU_ABN | 1.000 |  —  |  —  |  —  |  —  |
| AU_MEDICARE | 1.000 |  —  |  —  |  —  |  —  |
| AU_TFN | 1.000 |  —  |  —  |  —  |  —  |
| CREDENTIAL | 1.000 |  —  | 1.000 |  —  |  —  |
| CREDIT_CARD | 1.000 | 1.000 | 1.000 | 0.542 | 1.000 |
| EMAIL | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| IBAN | 1.000 |  —  | 1.000 |  —  | 1.000 |
| IP_ADDRESS | 1.000 | 0.612 | 1.000 | 1.000 | 1.000 |
| PERSON |  —  |  —  | 1.000 |  —  | 0.994 |
| PHONE | 0.930 | 0.371 | 1.000 | 0.612 | 0.623 |
| SSN | 1.000 | 1.000 | 1.000 | 0.751 | 0.751 |
| URL | 1.000 | 1.000 | 1.000 |  —  | 1.000 |

## Noise: top entity types emitted where nothing was planted (FP sources)

| tool | true FPs | type-confusions | notable phantom families |
|---|---|---|---|
| pii-svc | 17 | 1 | — |
| worka | 625 | 384 | HOSTNAME(151), ITIN(13), CRYPTO(1) |
| cloakrs | 0 | 43 | — |
| datafog | 291 | 193 | ZIP(99) |
| presidio | 876 | 1252 | DATE(723), DRIVER_LICENSE(331), BANK_ACCOUNT(233), LOCATION(98) |
