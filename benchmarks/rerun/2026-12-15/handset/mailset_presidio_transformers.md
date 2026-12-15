# Hand-written set: presidio-transformers

33 documents from `mailset/`. Hand-written, with the annotation convention in `handset/sentences.txt`. Not the synthetic corpus.

| scope | type | gold | predicted | exact P / R / F1 | relaxed P / R / F1 |
|---|---|---|---|---|---|
| all | PERSON | 22 | 28 | 0.536 / 0.682 / 0.600 | 0.786 / 1.000 / 0.880 |
| all | LOCATION | 7 | 10 | 0.600 / 0.857 / 0.706 | 0.700 / 1.000 / 0.824 |
| field | PERSON | 11 | 11 | 0.909 / 0.909 / 0.909 | 1.000 / 1.000 / 1.000 |
| field | LOCATION | 2 | 2 | 0.500 / 0.500 / 0.500 | 1.000 / 1.000 / 1.000 |
| greeting | PERSON | 5 | 5 | 0.200 / 0.200 / 0.200 | 1.000 / 1.000 / 1.000 |
| greeting | LOCATION | 1 | 1 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| neg | LOCATION | 3 | 3 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| signoff | PERSON | 6 | 12 | 0.333 / 0.667 / 0.444 | 0.500 / 1.000 / 0.667 |
| signoff | LOCATION | 1 | 4 | 0.250 / 1.000 / 0.400 | 0.250 / 1.000 / 0.400 |
