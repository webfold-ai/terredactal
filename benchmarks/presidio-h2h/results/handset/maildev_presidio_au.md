# Hand-written set: presidio-au

33 documents from `maildev/`. Hand-written, with the annotation convention in `handset/sentences.txt`. Not the synthetic corpus.

| scope | type | gold | predicted | exact P / R / F1 | relaxed P / R / F1 |
|---|---|---|---|---|---|
| all | PERSON | 23 | 22 | 0.773 / 0.739 / 0.756 | 0.909 / 0.870 / 0.889 |
| all | LOCATION | 8 | 8 | 0.875 / 0.875 / 0.875 | 0.875 / 0.875 / 0.875 |
| field | PERSON | 11 | 12 | 0.833 / 0.909 / 0.870 | 0.917 / 1.000 / 0.957 |
| field | LOCATION | 2 | 3 | 0.667 / 1.000 / 0.800 | 0.667 / 1.000 / 0.800 |
| greeting | PERSON | 6 | 6 | 0.833 / 0.833 / 0.833 | 0.833 / 0.833 / 0.833 |
| greeting | LOCATION | 2 | 1 | 1.000 / 0.500 / 0.667 | 1.000 / 0.500 / 0.667 |
| neg | LOCATION | 3 | 3 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| signoff | PERSON | 6 | 4 | 0.500 / 0.333 / 0.400 | 1.000 / 0.667 / 0.800 |
| signoff | LOCATION | 1 | 1 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
