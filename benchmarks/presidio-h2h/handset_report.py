#!/usr/bin/env python3
"""Scores findings on a hand-written PERSON/LOCATION set (handset/ = held-out, devset/ = tuning) with score.py's matcher.

    python3 handset_report.py --findings work/findings/handset_ner.jsonl --label terredactal-ner \
        --out-md results/handset.md --out-errors results/handset_errors.txt
    python3 handset_report.py --presidio work/findings/handset_presidio_au.findings.gz --label presidio-au ...
    python3 handset_report.py --set devset --findings ... --label ... --out-md ... --out-errors ...

`--findings` is terredactal's JSONL (byte offsets); `--presidio` is run_presidio.py's gz (code-point offsets,
threshold 0.0 unless `--threshold` says otherwise). Both go through the same matcher and the same two scored types.
Reports, per type, exact and relaxed P/R/F1 overall and per group (anglo, chinese, ... trap, ...), then
every false positive and false negative so nothing is hidden. `--type-map ADDRESS=LOCATION` maps an emitted type
to a scored one before scoring (off by default). The held-out set handset/ is hand-written (see
handset/sentences.txt for the annotation convention), is NOT the synthetic corpus, and must not be used to tune.
"""

import argparse
import json
import os
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import score  # noqa: E402

TYPES = ("PERSON", "LOCATION")


def load_presidio(path, threshold):
    import gzip

    out = {}
    with gzip.open(path, "rt", encoding="utf-8") as f:
        for line in f:
            d = json.loads(line)
            out[d["id"]] = [(score.common(t), s, e) for t, s, e, _ in d["resolved"][threshold]]
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--handset", default=os.path.join(HERE, "handset"))
    ap.add_argument("--findings", help="terredactal findings JSONL")
    ap.add_argument("--presidio", help="run_presidio.py findings .gz")
    ap.add_argument("--threshold", default="0.0", help="Presidio score threshold key in the .gz (default 0.0)")
    ap.add_argument("--set", dest="set_dir", help="directory with corpus.jsonl, gold.jsonl, groups.json (default: --handset)")
    ap.add_argument("--type-map", action="append", default=[], help="EMITTED=SCORED, e.g. ADDRESS=LOCATION")
    ap.add_argument("--types", default="PERSON,LOCATION", help="comma-separated scored types (default PERSON,LOCATION; AU_ACN for acnset/)")
    ap.add_argument("--max-errors", type=int, default=0, help="cap on the sentences listed in --out-errors (0 = all)")
    ap.add_argument("--note", help="replaces the 'Hand-written, ...' sentence in the report header")
    ap.add_argument("--first", type=int, default=0, help="score only the first N documents of the set (a prefix of a seeded sample)")
    ap.add_argument("--label", required=True)
    ap.add_argument("--out-md", required=True)
    ap.add_argument("--out-errors", required=True)
    a = ap.parse_args()
    global TYPES
    TYPES = tuple(a.types.split(","))

    if bool(a.findings) == bool(a.presidio):
        raise SystemExit("give exactly one of --findings (terredactal) or --presidio")
    base = a.set_dir or a.handset
    gold, _ = score.load_gold(os.path.join(base, "gold.jsonl"))
    texts = score.load_texts(os.path.join(base, "corpus.jsonl"))
    full_texts = texts
    if a.first:
        keep = list(texts)[: a.first]
        gold = {d: gold[d] for d in keep}
        texts = {d: texts[d] for d in keep}
    with open(os.path.join(base, "groups.json"), encoding="utf-8") as f:
        groups = json.load(f)
    groups = {d: g for d, g in groups.items() if d in gold}
    if a.presidio:
        preds = load_presidio(a.presidio, a.threshold)
    else:
        preds = score.load_terredactal(a.findings, full_texts)
    tmap = dict(m.split("=", 1) for m in a.type_map)
    preds = {d: [(tmap.get(t, t), s, e) for t, s, e in ps] for d, ps in preds.items()}
    preds = {d: [p for p in ps if p[0] in TYPES] for d, ps in preds.items()}  # only the scored types
    # "ignore" regions (gold.jsonl): spans of other, location-like kinds (street, building, postcode) that the tools
    # may legitimately report as LOCATION. A prediction that overlaps one and is not itself a gold span is dropped
    # from both the false-positive and the true-positive count. Empty for every set except the public corpora.
    ignore = {d["id"]: d.get("ignore", []) for d in score.load_jsonl(os.path.join(base, "gold.jsonl"))}
    gset = {d: set(g) for d, g in gold.items()}
    preds = {d: [p for p in ps if p in gset.get(d, ()) or not any(p[1] < ie and is_ < p[2] for is_, ie in ignore.get(d, []))]
             for d, ps in preds.items()}

    def table(ids):
        g = {d: gold[d] for d in ids}
        ex = score.score_all(g, preds, False)
        rl = score.score_all(g, preds, True)
        rows = []
        for t in TYPES:
            e, r = score.prf(*ex[t]), score.prf(*rl[t])
            rows.append((t, ex[t][2], ex[t][1], e, r))
        return rows

    note = a.note or ("Hand-written, with the annotation convention in `handset/sentences.txt`. Not the synthetic corpus.")
    lines = [f"# {'Scored set' if a.note else 'Hand-written set'}: {a.label}", "",
             f"{len(gold)} documents from `{os.path.basename(os.path.normpath(base))}/`. {note}", "",
             "| scope | type | gold | predicted | exact P / R / F1 | relaxed P / R / F1 |", "|---|---|---|---|---|---|"]
    allids = list(gold)
    by_group = defaultdict(list)
    for d, g in groups.items():
        by_group[g].append(d)
    for scope, ids in [("all", allids)] + [(g, by_group[g]) for g in sorted(by_group)]:
        for t, ng, npd, e, r in table(ids):
            if ng == 0 and npd == 0:
                continue
            lines.append(f"| {scope} | {t} | {ng} | {npd} | {e[0]:.3f} / {e[1]:.3f} / {e[2]:.3f} | "
                         f"{r[0]:.3f} / {r[1]:.3f} / {r[2]:.3f} |")
    with open(a.out_md, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")

    # every miss and every extra, exact-or-overlapping (relaxed) judgement shown as plain text
    err = []
    for d in allids:
        if a.max_errors and len([x for x in err if x.startswith("[")]) >= a.max_errors:
            break
        t = texts[d]
        g = [(ty, s, e) for ty, s, e in gold[d] if ty in TYPES]
        p = preds.get(d, [])
        gs, ps = set(g), set(p)
        miss = sorted(gs - ps, key=lambda x: x[1])
        extra = sorted(ps - gs, key=lambda x: x[1])
        if miss or extra:
            err.append(f"[{groups[d]}] {t}")
            for ty, s, e in miss:
                err.append(f"    MISSED/OFF   {ty:8} gold {t[s:e]!r} ({s},{e})")
            for ty, s, e in extra:
                err.append(f"    EXTRA/OFF    {ty:8} pred {t[s:e]!r} ({s},{e})")
    with open(a.out_errors, "w", encoding="utf-8", newline="\n") as f:
        f.write(f"# {a.label}: every PERSON/LOCATION gold span not reproduced exactly (MISSED/OFF) and every prediction "
                "that is not an exact gold span (EXTRA/OFF), per sentence. A boundary difference shows as one of each.\n")
        f.write("\n".join(err) + "\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
