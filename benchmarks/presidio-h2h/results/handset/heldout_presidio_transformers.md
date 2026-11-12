# Hand-written set: presidio-transformers

244 sentences from `handset/`. Hand-written, with the annotation convention in `handset/sentences.txt`. Not the synthetic corpus.

| scope | type | gold | predicted | exact P / R / F1 | relaxed P / R / F1 |
|---|---|---|---|---|---|
| all | PERSON | 192 | 188 | 0.830 / 0.812 / 0.821 | 0.952 / 0.932 / 0.942 |
| all | LOCATION | 211 | 188 | 0.878 / 0.782 / 0.827 | 0.936 / 0.834 / 0.882 |
| aboriginal | PERSON | 5 | 6 | 0.833 / 1.000 / 0.909 | 0.833 / 1.000 / 0.909 |
| aboriginal | LOCATION | 30 | 29 | 0.828 / 0.800 / 0.814 | 0.931 / 0.900 / 0.915 |
| anglo | PERSON | 31 | 30 | 0.767 / 0.742 / 0.754 | 1.000 / 0.968 / 0.984 |
| anglo | LOCATION | 20 | 20 | 0.950 / 0.950 / 0.950 | 1.000 / 1.000 / 1.000 |
| arabic | PERSON | 15 | 15 | 0.733 / 0.733 / 0.733 | 1.000 / 1.000 / 1.000 |
| arabic | LOCATION | 15 | 14 | 1.000 / 0.933 / 0.966 | 1.000 / 0.933 / 0.966 |
| chinese | PERSON | 19 | 19 | 0.895 / 0.895 / 0.895 | 1.000 / 1.000 / 1.000 |
| chinese | LOCATION | 17 | 16 | 0.938 / 0.882 / 0.909 | 0.938 / 0.882 / 0.909 |
| greek | PERSON | 11 | 11 | 0.818 / 0.818 / 0.818 | 1.000 / 1.000 / 1.000 |
| greek | LOCATION | 10 | 9 | 1.000 / 0.900 / 0.947 | 1.000 / 0.900 / 0.947 |
| indian | PERSON | 18 | 19 | 0.789 / 0.833 / 0.811 | 0.947 / 1.000 / 0.973 |
| indian | LOCATION | 17 | 16 | 1.000 / 0.941 / 0.970 | 1.000 / 0.941 / 0.970 |
| mixed | PERSON | 45 | 47 | 0.915 / 0.956 / 0.935 | 0.957 / 1.000 / 0.978 |
| mixed | LOCATION | 38 | 35 | 0.857 / 0.789 / 0.822 | 0.943 / 0.868 / 0.904 |
| script | PERSON | 8 | 0 | 0.000 / 0.000 / 0.000 | 0.000 / 0.000 / 0.000 |
| script | LOCATION | 8 | 0 | 0.000 / 0.000 / 0.000 | 0.000 / 0.000 / 0.000 |
| trap | PERSON | 29 | 27 | 0.926 / 0.862 / 0.893 | 0.926 / 0.862 / 0.893 |
| trap | LOCATION | 18 | 20 | 0.650 / 0.722 / 0.684 | 0.750 / 0.833 / 0.789 |
| vietnamese | PERSON | 11 | 12 | 0.667 / 0.727 / 0.696 | 0.917 / 1.000 / 0.957 |
| vietnamese | LOCATION | 10 | 7 | 0.857 / 0.600 / 0.706 | 0.857 / 0.600 / 0.706 |
| world | PERSON | 0 | 2 | 0.000 / 0.000 / 0.000 | 0.000 / 0.000 / 0.000 |
| world | LOCATION | 28 | 22 | 0.864 / 0.679 / 0.760 | 0.955 / 0.750 / 0.840 |
