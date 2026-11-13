# Scores (2000 documents)

self-check ok: gold vs gold = 1.000 for every type; exact TP <= relaxed TP

## Headline: presidio-default vs terredactal-det

Scored types (7): CREDIT_CARD, EMAIL, IBAN, IP_ADDRESS, PHONE, URL, US_SSN

| system | exact P | exact R | exact F1 | relaxed P | relaxed R | relaxed F1 | gold | hard-neg FP |
|---|---|---|---|---|---|---|---|---|
| presidio-default | 0.723 | 0.842 | 0.778 | 0.805 | 0.938 | 0.867 | 5146 | 525 |
| terredactal-det | 0.997 | 1.000 | 0.998 | 0.997 | 1.000 | 0.998 | 5146 | 17 |

Supported by presidio-default only (not scored against the other tool): LOCATION, PERSON

| type | gold | exact P | exact R | exact F1 | relaxed R | relaxed F1 |
|---|---|---|---|---|---|---|
| LOCATION | 939 | 0.699 | 0.816 | 0.753 | 0.826 | 0.763 |
| PERSON | 2773 | 0.794 | 0.782 | 0.788 | 0.930 | 0.937 |

Supported by terredactal-det only (not scored against the other tool): AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN

| type | gold | exact P | exact R | exact F1 | relaxed R | relaxed F1 |
|---|---|---|---|---|---|---|
| AU_ABN | 481 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| AU_ACN | 379 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| AU_MEDICARE | 328 | 0.948 | 1.000 | 0.973 | 1.000 | 0.973 |
| AU_TFN | 352 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |

## Headline: presidio-au vs terredactal-det

Scored types (11): AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN, CREDIT_CARD, EMAIL, IBAN, IP_ADDRESS, PHONE, URL, US_SSN

| system | exact P | exact R | exact F1 | relaxed P | relaxed R | relaxed F1 | gold | hard-neg FP |
|---|---|---|---|---|---|---|---|---|
| presidio-au | 0.830 | 0.876 | 0.852 | 0.900 | 0.950 | 0.924 | 6686 | 561 |
| terredactal-det | 0.995 | 1.000 | 0.997 | 0.995 | 1.000 | 0.997 | 6686 | 35 |

Supported by presidio-au only (not scored against the other tool): LOCATION, PERSON

| type | gold | exact P | exact R | exact F1 | relaxed R | relaxed F1 |
|---|---|---|---|---|---|---|
| LOCATION | 939 | 0.701 | 0.816 | 0.754 | 0.826 | 0.764 |
| PERSON | 2773 | 0.794 | 0.782 | 0.788 | 0.930 | 0.937 |

## Headline: presidio-patterns vs terredactal-det

Scored types (11): AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN, CREDIT_CARD, EMAIL, IBAN, IP_ADDRESS, PHONE, URL, US_SSN

| system | exact P | exact R | exact F1 | relaxed P | relaxed R | relaxed F1 | gold | hard-neg FP |
|---|---|---|---|---|---|---|---|---|
| presidio-patterns | 0.809 | 0.907 | 0.855 | 0.876 | 0.981 | 0.925 | 6686 | 783 |
| terredactal-det | 0.995 | 1.000 | 0.997 | 0.995 | 1.000 | 0.997 | 6686 | 35 |

## Headline: presidio-au vs terredactal-ner

Scored types (13): AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN, CREDIT_CARD, EMAIL, IBAN, IP_ADDRESS, LOCATION, PERSON, PHONE, URL, US_SSN

| system | exact P | exact R | exact F1 | relaxed P | relaxed R | relaxed F1 | gold | hard-neg FP |
|---|---|---|---|---|---|---|---|---|
| presidio-au | 0.808 | 0.846 | 0.826 | 0.892 | 0.934 | 0.912 | 10398 | 619 |
| terredactal-ner | 0.991 | 0.978 | 0.985 | 0.992 | 0.978 | 0.985 | 10398 | 35 |

## Headline: presidio-default vs terredactal-ner

Scored types (9): CREDIT_CARD, EMAIL, IBAN, IP_ADDRESS, LOCATION, PERSON, PHONE, URL, US_SSN

| system | exact P | exact R | exact F1 | relaxed P | relaxed R | relaxed F1 | gold | hard-neg FP |
|---|---|---|---|---|---|---|---|---|
| presidio-default | 0.740 | 0.820 | 0.778 | 0.833 | 0.924 | 0.876 | 8858 | 583 |
| terredactal-ner | 0.992 | 0.974 | 0.983 | 0.992 | 0.975 | 0.983 | 8858 | 17 |

Supported by terredactal-ner only (not scored against the other tool): AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN

| type | gold | exact P | exact R | exact F1 | relaxed R | relaxed F1 |
|---|---|---|---|---|---|---|
| AU_ABN | 481 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| AU_ACN | 379 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| AU_MEDICARE | 328 | 0.948 | 1.000 | 0.973 | 1.000 | 0.973 |
| AU_TFN | 352 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |

## Headline: presidio-au vs terredactal-ner-before-cues

Scored types (13): AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN, CREDIT_CARD, EMAIL, IBAN, IP_ADDRESS, LOCATION, PERSON, PHONE, URL, US_SSN

| system | exact P | exact R | exact F1 | relaxed P | relaxed R | relaxed F1 | gold | hard-neg FP |
|---|---|---|---|---|---|---|---|---|
| presidio-au | 0.808 | 0.846 | 0.826 | 0.892 | 0.934 | 0.912 | 10398 | 619 |
| terredactal-ner-before-cues | 0.991 | 0.959 | 0.975 | 0.991 | 0.959 | 0.975 | 10398 | 35 |

## Per type, exact match

| type | gold | presidio-default P / R / F1 | presidio-au P / R / F1 | presidio-patterns P / R / F1 | terredactal-det P / R / F1 | terredactal-ner P / R / F1 | terredactal-ner-before-cues P / R / F1 |
|---|---|---|---|---|---|---|---|
| AU_ABN | 481 | n/a | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| AU_ACN | 379 | n/a | 0.969 / 1.000 / 0.984 | 0.969 / 1.000 / 0.984 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| AU_MEDICARE | 328 | n/a | 1.000 / 0.957 / 0.978 | 1.000 / 0.960 / 0.980 | 0.948 / 1.000 / 0.973 | 0.948 / 1.000 / 0.973 | 0.948 / 1.000 / 0.973 |
| AU_TFN | 352 | n/a | 0.962 / 0.997 / 0.979 | 0.962 / 1.000 / 0.981 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| CREDIT_CARD | 462 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| EMAIL | 1573 | 0.885 / 0.862 / 0.873 | 0.885 / 0.862 / 0.873 | 0.887 / 0.887 / 0.887 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| IBAN | 389 | 0.997 / 0.900 / 0.946 | 0.997 / 0.900 / 0.946 | 0.997 / 0.910 / 0.952 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| IP_ADDRESS | 893 | 1.000 / 0.966 / 0.983 | 1.000 / 0.966 / 0.983 | 1.000 / 0.982 / 0.991 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| LOCATION | 939 | 0.699 / 0.816 / 0.753 | 0.701 / 0.816 / 0.754 | n/a | n/a | 0.939 / 0.836 / 0.885 | 0.939 / 0.836 / 0.885 |
| PERSON | 2773 | 0.794 / 0.782 / 0.788 | 0.794 / 0.782 / 0.788 | n/a | n/a | 0.999 / 0.974 / 0.986 | 0.999 / 0.901 / 0.948 |
| PHONE | 1044 | 0.519 / 0.815 / 0.634 | 0.630 / 0.815 / 0.711 | 0.605 / 0.946 / 0.738 | 0.984 / 1.000 / 0.992 | 0.984 / 1.000 / 0.992 | 0.984 / 1.000 / 0.992 |
| URL | 519 | 0.314 / 0.356 / 0.334 | 0.314 / 0.356 / 0.334 | 0.318 / 0.368 / 0.341 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| US_SSN | 266 | 0.477 / 0.996 / 0.645 | 0.736 / 0.996 / 0.847 | 0.613 / 1.000 / 0.760 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |

## Per type, relaxed match

| type | gold | presidio-default P / R / F1 | presidio-au P / R / F1 | presidio-patterns P / R / F1 | terredactal-det P / R / F1 | terredactal-ner P / R / F1 | terredactal-ner-before-cues P / R / F1 |
|---|---|---|---|---|---|---|---|
| AU_ABN | 481 | n/a | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| AU_ACN | 379 | n/a | 0.969 / 1.000 / 0.984 | 0.969 / 1.000 / 0.984 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| AU_MEDICARE | 328 | n/a | 1.000 / 0.957 / 0.978 | 1.000 / 0.960 / 0.980 | 0.948 / 1.000 / 0.973 | 0.948 / 1.000 / 0.973 | 0.948 / 1.000 / 0.973 |
| AU_TFN | 352 | n/a | 0.962 / 0.997 / 0.979 | 0.962 / 1.000 / 0.981 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| CREDIT_CARD | 462 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| EMAIL | 1573 | 1.000 / 0.975 / 0.987 | 1.000 / 0.975 / 0.987 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| IBAN | 389 | 1.000 / 0.902 / 0.949 | 1.000 / 0.902 / 0.949 | 1.000 / 0.913 / 0.954 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| IP_ADDRESS | 893 | 1.000 / 0.966 / 0.983 | 1.000 / 0.966 / 0.983 | 1.000 / 0.982 / 0.991 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| LOCATION | 939 | 0.708 / 0.826 / 0.763 | 0.710 / 0.826 / 0.764 | n/a | n/a | 0.941 / 0.838 / 0.887 | 0.941 / 0.838 / 0.887 |
| PERSON | 2773 | 0.944 / 0.930 / 0.937 | 0.944 / 0.930 / 0.937 | n/a | n/a | 0.999 / 0.974 / 0.986 | 0.999 / 0.901 / 0.948 |
| PHONE | 1044 | 0.543 / 0.853 / 0.664 | 0.660 / 0.853 / 0.744 | 0.629 / 0.985 / 0.768 | 0.984 / 1.000 / 0.992 | 0.984 / 1.000 / 0.992 | 0.984 / 1.000 / 0.992 |
| URL | 519 | 0.785 / 0.892 / 0.835 | 0.785 / 0.892 / 0.835 | 0.783 / 0.906 / 0.840 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| US_SSN | 266 | 0.477 / 0.996 / 0.645 | 0.736 / 0.996 / 0.847 | 0.613 / 1.000 / 0.760 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |

## Emitted native types (per system, over the whole corpus)

- presidio-default: CREDIT_CARD, DATE_TIME, EMAIL, IBAN, IP_ADDRESS, LOCATION, MEDICAL_LICENSE, NRP, PERSON, PHONE, UK_NHS, URL, US_BANK_NUMBER, US_DRIVER_LICENSE, US_ITIN, US_PASSPORT, US_SSN, UUID
- presidio-au: AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN, CREDIT_CARD, DATE_TIME, EMAIL, IBAN, IP_ADDRESS, LOCATION, MEDICAL_LICENSE, NRP, PERSON, PHONE, UK_NHS, URL, US_BANK_NUMBER, US_DRIVER_LICENSE, US_ITIN, US_PASSPORT, US_SSN, UUID
- presidio-patterns: AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN, CREDIT_CARD, DATE_TIME, EMAIL, IBAN, IP_ADDRESS, MEDICAL_LICENSE, PHONE, UK_NHS, URL, US_BANK_NUMBER, US_DRIVER_LICENSE, US_ITIN, US_PASSPORT, US_SSN, UUID
- terredactal-det: AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN, CREDIT_CARD, EMAIL, IBAN, IP_ADDRESS, PHONE, URL, US_SSN
- terredactal-ner: ADDRESS, AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN, BANK_ACCOUNT, CREDIT_CARD, DATE_OF_BIRTH, DRIVER_LICENCE, EMAIL, IBAN, IP_ADDRESS, LOCATION, ORGANIZATION, PASSWORD, PERSON, PHONE, URL, USERNAME, US_SSN
- terredactal-ner-before-cues: ADDRESS, AU_ABN, AU_ACN, AU_MEDICARE, AU_TFN, BANK_ACCOUNT, CREDIT_CARD, DATE_OF_BIRTH, DRIVER_LICENCE, EMAIL, IBAN, IP_ADDRESS, LOCATION, ORGANIZATION, PASSWORD, PERSON, PHONE, URL, USERNAME, US_SSN
