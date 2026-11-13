#!/usr/bin/env python3
"""Builds acnset/corpus.jsonl, gold.jsonl, groups.json from acnset/sentences.txt (see the header there).

    python3 build_acnset.py --out acnset

Numbers are drawn from fixed seeded pools (seed 20261112, or --seed), so the files are reproducible byte for byte. Every ACN in the
pool passes the ASIC check (weights 8..1 on the first eight digits, check digit = (10 - sum mod 10) mod 10); every
`{i:K}` number fails it. Offsets are code points, as in the other sets. The script verifies that every marked span
passes the ACN check and that every `{i:K}` fails it.
"""

import argparse
import json
import os
import random
import re

HERE = os.path.dirname(os.path.abspath(__file__))
SEED = 20261112  # default; the dev set (acndev/) uses --seed 20261113
POOL_ACN = 90
POOL_BAD = 10


def acn_check(d9):
    s = sum(int(c) * w for c, w in zip(d9[:8], range(8, 0, -1)))
    return (10 - s % 10) % 10 == int(d9[8])


def pools(seed=SEED):
    rng = random.Random(seed)
    good, bad = [], []
    while len(good) < POOL_ACN:
        d8 = "".join(str(rng.randrange(10)) for _ in range(8))
        s = sum(int(c) * w for c, w in zip(d8, range(8, 0, -1)))
        good.append(d8 + str((10 - s % 10) % 10))
    while len(bad) < POOL_BAD:
        d9 = "".join(str(rng.randrange(10)) for _ in range(9))
        if not acn_check(d9):
            bad.append(d9)
    return good, bad


def spaced(d, sep=" "):
    return d[:3] + sep + d[3:6] + sep + d[6:]


PH = re.compile(r"\{([achi]):(\d+)\}")
MARK = re.compile(r"\[\[(.+?)\]\]")


def build_line(text, good, bad):
    def sub(m):
        k, i = m.group(1), int(m.group(2))
        if k == "i":
            return spaced(bad[i])
        d = good[i]
        return {"a": spaced(d), "c": d, "h": spaced(d, "-")}[k]

    text = PH.sub(sub, text).replace("\\n", "\n").replace("\\t", "\t").replace("\\r", "\r")
    out, ents, last, n = [], [], 0, 0
    for m in MARK.finditer(text):
        pre = text[last : m.start()]
        out.append(pre)
        n += len(pre)
        ents.append({"type": "AU_ACN", "start": n, "end": n + len(m.group(1))})
        out.append(m.group(1))
        n += len(m.group(1))
        last = m.end()
    out.append(text[last:])
    return "".join(out), ents


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default=os.path.join(HERE, "acnset", "sentences.txt"))
    ap.add_argument("--out", required=True)
    ap.add_argument("--seed", type=int, default=SEED)
    a = ap.parse_args()
    good, bad = pools(a.seed)
    os.makedirs(a.out, exist_ok=True)
    docs, golds, groups = [], [], {}
    with open(a.src, encoding="utf-8") as f:
        for raw in f:
            raw = raw.rstrip("\n")
            if not raw or raw.startswith("#"):
                continue
            group, text = raw.split("\t", 1)
            text, ents = build_line(text, good, bad)
            did = f"a{len(docs):04d}"
            for e in ents:
                digits = re.sub(r"\D", "", text[e["start"] : e["end"]])
                assert len(digits) == 9 and acn_check(digits), (did, text)
            docs.append({"id": did, "text": text})
            golds.append({"id": did, "entities": ents, "negatives": []})
            groups[did] = group
    for name, rows in (("corpus.jsonl", docs), ("gold.jsonl", golds)):
        with open(os.path.join(a.out, name), "w", encoding="utf-8", newline="\n") as f:
            for r in rows:
                f.write(json.dumps(r, ensure_ascii=False) + "\n")
    with open(os.path.join(a.out, "groups.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(groups, f, indent=1)
    print(f"{len(docs)} sentences, {sum(len(g['entities']) for g in golds)} gold AU_ACN spans -> {a.out}")


if __name__ == "__main__":
    main()
