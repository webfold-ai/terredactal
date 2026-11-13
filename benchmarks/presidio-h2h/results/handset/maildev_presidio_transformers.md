# Hand-written set: presidio-transformers

33 documents from `maildev/`. Hand-written, with the annotation convention in `handset/sentences.txt`. Not the synthetic corpus.

| scope | type | gold | predicted | exact P / R / F1 | relaxed P / R / F1 |
|---|---|---|---|---|---|
| all | PERSON | 23 | 29 | 0.483 / 0.609 / 0.538 | 0.724 / 0.913 / 0.808 |
| all | LOCATION | 8 | 8 | 0.500 / 0.500 / 0.500 | 0.625 / 0.625 / 0.625 |
| field | PERSON | 11 | 11 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| field | LOCATION | 2 | 2 | 0.500 / 0.500 / 0.500 | 1.000 / 1.000 / 1.000 |
| greeting | PERSON | 6 | 7 | 0.143 / 0.167 / 0.154 | 0.714 / 0.833 / 0.769 |
| greeting | LOCATION | 2 | 1 | 1.000 / 0.500 / 0.667 | 1.000 / 0.500 / 0.667 |
| neg | PERSON | 0 | 1 | 0.000 / 0.000 / 0.000 | 0.000 / 0.000 / 0.000 |
| neg | LOCATION | 3 | 2 | 1.000 / 0.667 / 0.800 | 1.000 / 0.667 / 0.800 |
| signoff | PERSON | 6 | 10 | 0.200 / 0.333 / 0.250 | 0.500 / 0.833 / 0.625 |
| signoff | LOCATION | 1 | 3 | 0.000 / 0.000 / 0.000 | 0.000 / 0.000 / 0.000 |
