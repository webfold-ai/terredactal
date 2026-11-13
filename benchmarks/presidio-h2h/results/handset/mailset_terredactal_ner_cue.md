# Hand-written set: terredactal-ner-cue

33 documents from `mailset/`. Hand-written, with the annotation convention in `handset/sentences.txt`. Not the synthetic corpus.

| scope | type | gold | predicted | exact P / R / F1 | relaxed P / R / F1 |
|---|---|---|---|---|---|
| all | PERSON | 22 | 23 | 0.957 / 1.000 / 0.978 | 0.957 / 1.000 / 0.978 |
| all | LOCATION | 7 | 6 | 1.000 / 0.857 / 0.923 | 1.000 / 0.857 / 0.923 |
| field | PERSON | 11 | 11 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| field | LOCATION | 2 | 1 | 1.000 / 0.500 / 0.667 | 1.000 / 0.500 / 0.667 |
| greeting | PERSON | 5 | 5 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| greeting | LOCATION | 1 | 1 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| neg | PERSON | 0 | 1 | 0.000 / 0.000 / 0.000 | 0.000 / 0.000 / 0.000 |
| neg | LOCATION | 3 | 3 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| signoff | PERSON | 6 | 6 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
| signoff | LOCATION | 1 | 1 | 1.000 / 1.000 / 1.000 | 1.000 / 1.000 / 1.000 |
