#!/usr/bin/env python3
"""Turns handset/sentences.txt (hand-written, inline-annotated) into corpus.jsonl / gold.jsonl in the
same format score.py reads for the synthetic corpus (offsets are code points).

    python3 build_handset.py --out handset            # writes handset/corpus.jsonl, handset/gold.jsonl, handset/groups.json
"""

import argparse
import json
import os
import re
import sys

TAG = re.compile(r"\[([PL]):([^\[\]]+)\]")
KIND = {"P": "PERSON", "L": "LOCATION"}


def parse(line):
    text, ents, last, out_len = [], [], 0, 0
    for m in TAG.finditer(line):
        pre = line[last : m.start()]
        text.append(pre)
        out_len += len(pre)
        ents.append({"type": KIND[m.group(1)], "start": out_len, "end": out_len + len(m.group(2))})
        text.append(m.group(2))
        out_len += len(m.group(2))
        last = m.end()
    text.append(line[last:])
    return "".join(text), ents


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "handset", "sentences.txt"))
    ap.add_argument("--out", required=True)
    ap.add_argument("--unescape", action="store_true", help="turn the two characters \\n in a line into a line break (multi-line documents)")
    ap.add_argument("--prefix", default="h", help="document id prefix")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    docs, golds, groups = [], [], {}
    with open(a.src, encoding="utf-8") as f:
        for n, raw in enumerate(f):
            raw = raw.rstrip("\n")
            if not raw.strip() or raw.startswith("#"):
                continue
            group, line = raw.split("\t", 1)
            if a.unescape:
                line = line.replace("\\n", "\n")
            text, ents = parse(line)
            assert "[P:" not in text and "[L:" not in text, raw
            doc_id = f"{a.prefix}{len(docs):04d}"
            docs.append({"id": doc_id, "text": text})
            golds.append({"id": doc_id, "entities": ents, "negatives": []})
            groups[doc_id] = group
    for name, rows in (("corpus.jsonl", docs), ("gold.jsonl", golds)):
        with open(os.path.join(a.out, name), "w", encoding="utf-8", newline="\n") as f:
            for r in rows:
                f.write(json.dumps(r, ensure_ascii=False) + "\n")
    with open(os.path.join(a.out, "groups.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(groups, f, ensure_ascii=False, indent=0)
    n_p = sum(1 for g in golds for e in g["entities"] if e["type"] == "PERSON")
    n_l = sum(1 for g in golds for e in g["entities"] if e["type"] == "LOCATION")
    print(f"{len(docs)} sentences, {n_p} PERSON, {n_l} LOCATION", file=sys.stderr)


if __name__ == "__main__":
    main()
