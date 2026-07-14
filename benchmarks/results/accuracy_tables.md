
## Headline — universal-4 (EMAIL, PHONE, CREDIT_CARD, IP_ADDRESS), micro-averaged

| tool | precision | recall | F1 | overall precision | true FPs | type-confusions |
|---|---|---|---|---|---|---|
| pii-svc | 1.000 | 0.824 | 0.903 | 0.991 | 14 | 55 |

## Per-family RECALL (over the families planted in the corpus)

| family | pii-svc |
|---|---|
| ADDRESS *(NER)* | 1.000 |
| AU_ABN | 0.829 |
| AU_MEDICARE | 0.923 |
| AU_TFN | 0.925 |
| CREDENTIAL | 0.985 |
| CREDIT_CARD | 0.957 |
| EMAIL | 0.931 |
| IBAN | 0.802 |
| IP_ADDRESS | 0.771 |
| PERSON *(NER)* | 1.000 |
| PHONE | 0.665 |
| SSN | 0.917 |
| URL | 1.000 |

## Per-family PRECISION (over the families planted in the corpus)

| family | pii-svc |
|---|---|
| ADDRESS | 1.000 |
| AU_ABN | 1.000 |
| AU_MEDICARE | 1.000 |
| AU_TFN | 0.860 |
| CREDENTIAL | 1.000 |
| CREDIT_CARD | 1.000 |
| EMAIL | 1.000 |
| IBAN | 1.000 |
| IP_ADDRESS | 1.000 |
| PERSON | 1.000 |
| PHONE | 1.000 |
| SSN | 1.000 |
| URL | 1.000 |

## Noise: top entity types emitted where nothing was planted (FP sources)

| tool | true FPs | type-confusions | notable phantom families |
|---|---|---|---|
| pii-svc | 14 | 55 | NHS(3) |
