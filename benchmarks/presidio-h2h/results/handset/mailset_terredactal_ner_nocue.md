# Hand-written set: terredactal-ner-nocue

33 documents from `mailset/`. Hand-written, with the annotation convention in `handset/sentences.txt`. Not the synthetic corpus.

| scope | type | gold | predicted | exact P / R / F1 | relaxed P / R / F1 |
|---|---|---|---|---|---|
| all | PERSON | 22 | 20 | 0.950 / 0.864 / 0.905 | 0.950 / 0.864 / 0.905 |
| all | LOCATION | 7 | 6 | 1.000 / 0.857 / 0.923 | 1.000 / 0.857 / 0.923 |
| field | PERSON | 11 | 9 | 1.000 / 0.818 / 0.900 | 1.000 / 0.818 / 0.900 |
| field | LOCATION | 2 | 1 | 1.000 / 0.500 / 0.667 | 1.000 / 0.500 / 0.667 |
| greeting | PERSON | 5 | 5 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| greeting | LOCATION | 1 | 1 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| neg | PERSON | 0 | 1 | 0.000 / 0.000 / 0.000 | 0.000 / 0.000 / 0.000 |
| neg | LOCATION | 3 | 3 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| signoff | PERSON | 6 | 5 | 1.000 / 0.833 / 0.909 | 1.000 / 0.833 / 0.909 |
| signoff | LOCATION | 1 | 1 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
