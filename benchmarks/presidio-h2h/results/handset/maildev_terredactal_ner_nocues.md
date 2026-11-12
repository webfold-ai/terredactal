# Hand-written set: base

33 documents from `maildev/`. Hand-written, with the annotation convention in `handset/sentences.txt`. Not the synthetic corpus.

| scope | type | gold | predicted | exact P / R / F1 | relaxed P / R / F1 |
|---|---|---|---|---|---|
| all | PERSON | 23 | 20 | 0.950 / 0.826 / 0.884 | 0.950 / 0.826 / 0.884 |
| all | LOCATION | 8 | 8 | 0.875 / 0.875 / 0.875 | 0.875 / 0.875 / 0.875 |
| field | PERSON | 11 | 8 | 1.000 / 0.727 / 0.842 | 1.000 / 0.727 / 0.842 |
| field | LOCATION | 2 | 1 | 1.000 / 0.500 / 0.667 | 1.000 / 0.500 / 0.667 |
| greeting | PERSON | 6 | 6 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| greeting | LOCATION | 2 | 3 | 0.667 / 1.000 / 0.800 | 0.667 / 1.000 / 0.800 |
| neg | PERSON | 0 | 1 | 0.000 / 0.000 / 0.000 | 0.000 / 0.000 / 0.000 |
| neg | LOCATION | 3 | 3 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| signoff | PERSON | 6 | 5 | 1.000 / 0.833 / 0.909 | 1.000 / 0.833 / 0.909 |
| signoff | LOCATION | 1 | 1 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
