# Hand-written set: presidio-au

33 documents from `mailset/`. Hand-written, with the annotation convention in `handset/sentences.txt`. Not the synthetic corpus.

| scope | type | gold | predicted | exact P / R / F1 | relaxed P / R / F1 |
|---|---|---|---|---|---|
| all | PERSON | 22 | 22 | 0.727 / 0.727 / 0.727 | 0.909 / 0.909 / 0.909 |
| all | LOCATION | 7 | 7 | 0.857 / 0.857 / 0.857 | 0.857 / 0.857 / 0.857 |
| field | PERSON | 11 | 12 | 0.833 / 0.909 / 0.870 | 0.917 / 1.000 / 0.957 |
| field | LOCATION | 2 | 2 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| greeting | PERSON | 5 | 3 | 1.000 / 0.600 / 0.750 | 1.000 / 0.600 / 0.750 |
| greeting | LOCATION | 1 | 1 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| neg | PERSON | 0 | 1 | 0.000 / 0.000 / 0.000 | 0.000 / 0.000 / 0.000 |
| neg | LOCATION | 3 | 2 | 1.000 / 0.667 / 0.800 | 1.000 / 0.667 / 0.800 |
| signoff | PERSON | 6 | 6 | 0.500 / 0.500 / 0.500 | 1.000 / 1.000 / 1.000 |
| signoff | LOCATION | 1 | 2 | 0.500 / 1.000 / 0.667 | 0.500 / 1.000 / 0.667 |
