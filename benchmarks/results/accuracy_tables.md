
## Headline — universal-4 (EMAIL, PHONE, CREDIT_CARD, IP_ADDRESS), micro-averaged

| tool | precision | recall | F1 | overall precision | true FPs | type-confusions |
|---|---|---|---|---|---|---|
| pii-svc | 0.973 | 0.803 | 0.880 | 0.981 | 19 | 28 |
| worka | 0.609 | 0.990 | 0.754 | 0.617 | 651 | 394 |
| cloakrs | 1.000 | 0.895 | 0.945 | 1.000 | 0 | 28 |
| datafog | 0.741 | 0.903 | 0.814 | 0.732 | 322 | 190 |
| presidio | 0.870 | 0.980 | 0.922 | 0.570 | 935 | 1217 |

## Per-family RECALL (over the families planted in the corpus)

| family | pii-svc | worka | cloakrs | datafog | presidio |
|---|---|---|---|---|---|
| ADDRESS *(NER)* | 0.000 | 0.000 | 1.000 | 0.000 | 0.000 |
| AU_ABN | 0.446 | 0.000 | 0.000 | 0.000 | 0.000 |
| AU_MEDICARE | 0.532 | 0.000 | 0.000 | 0.000 | 0.000 |
| AU_TFN | 0.461 | 0.000 | 0.000 | 0.000 | 0.000 |
| CREDENTIAL | 0.917 | 0.000 | 0.509 | 0.000 | 0.000 |
| CREDIT_CARD | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| EMAIL | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| IBAN | 0.000 | 0.000 | 0.979 | 0.000 | 0.495 |
| IP_ADDRESS | 0.829 | 1.000 | 0.791 | 0.829 | 1.000 |
| PERSON *(NER)* | 0.000 | 0.000 | 0.890 | 0.000 | 0.981 |
| PHONE | 0.432 | 0.966 | 0.791 | 0.791 | 0.927 |
| SSN | 0.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| URL | 0.000 | 1.000 | 1.000 | 0.000 | 1.000 |

## Per-family PRECISION (over the families planted in the corpus)

| family | pii-svc | worka | cloakrs | datafog | presidio |
|---|---|---|---|---|---|
| ADDRESS |  —  |  —  | 1.000 |  —  |  —  |
| AU_ABN | 1.000 |  —  |  —  |  —  |  —  |
| AU_MEDICARE | 1.000 |  —  |  —  |  —  |  —  |
| AU_TFN | 1.000 |  —  |  —  |  —  |  —  |
| CREDENTIAL | 1.000 |  —  | 1.000 |  —  |  —  |
| CREDIT_CARD | 1.000 | 1.000 | 1.000 | 0.552 | 1.000 |
| EMAIL | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| IBAN |  —  |  —  | 1.000 |  —  | 1.000 |
| IP_ADDRESS | 1.000 | 0.581 | 1.000 | 1.000 | 1.000 |
| PERSON |  —  |  —  | 1.000 |  —  | 0.993 |
| PHONE | 0.842 | 0.363 | 1.000 | 0.629 | 0.640 |
| SSN |  —  | 1.000 | 1.000 | 0.683 | 0.683 |
| URL |  —  | 1.000 | 1.000 |  —  | 1.000 |

## Noise: top entity types emitted where nothing was planted (FP sources)

| tool | true FPs | type-confusions | notable phantom families |
|---|---|---|---|
| pii-svc | 19 | 28 | — |
| worka | 651 | 394 | HOSTNAME(170), ITIN(17), CRYPTO(3), ROUTING(1) |
| cloakrs | 0 | 28 | — |
| datafog | 322 | 190 | ZIP(92) |
| presidio | 935 | 1217 | DATE(803), DRIVER_LICENSE(301), BANK_ACCOUNT(219), LOCATION(81) |
