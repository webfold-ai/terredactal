#!/usr/bin/env python3
"""Measures candidate ACN context rules on the corpus, independently of the Rust implementation.

    python3 acn_rule_probe.py            # prints a markdown table

Candidates: every nine-digit number (bare, or NNN NNN NNN / NNN-NNN-NNN) that is not part of a longer digit
group and passes the ACN check. For each rule, a candidate is "reported" if the rule accepts it; scored
against the gold AU_ACN spans (exact), and false positives are attributed to what they overlap.

Rules:
  none     checksum only (what a naive recogniser does)
  window   an ACN keyword anywhere within 40 bytes either side (the existing context window)
  before   an ACN keyword DIRECTLY before the number (only separators / "no." between): the shipped rule

The corpus cannot tell the rules apart: its nine-digit non-ACN numbers (TFN positives, TFN lookalikes) are
generated to FAIL the ACN check, so a checksum-only recogniser also scores 379/379 on it. The second table is
therefore a STRESS test built from the same corpus: every nine-digit TFN positive and TFN lookalike
(679 numbers, in contexts like "using TFN", "reference", "batch_id =", "barcode") is replaced, in the same
layout, by a random number that PASSES the ACN check. Anything a rule reports there is a false positive.
This probe is a stand-in for the Rust rule (it ignores the TFN tie-break, which the corpus cannot exercise:
gen_corpus.py keeps TFN and ACN positives disjoint); the Rust results are in results/results.md.
"""

import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
W = (8, 7, 6, 5, 4, 3, 2, 1)
CAND = re.compile(r"(?<![\d])(?<!\d[ \-])(\d{3}[ \-]\d{3}[ \-]\d{3}|\d{9})(?![\d])(?![ \-.]\d)")
KW = re.compile(r"(acn|a\.c\.n\.?|australian company number|company no(?:\.|umber)?|pty\.? ?ltd\.?|pty\.? ?limited|ltd\.?|proprietary limited)")
BEFORE = re.compile(
    r"(?:\b(?:acn|a\.c\.n\.?|australian company number|company number|company no\.?|pty\.? ?ltd\.?|pty\.? ?limited|"
    r"proprietary limited|ltd\.?))(?:\s|[:=#\-,(\"'])*(?:(?:no\.?|number)(?:\s|[:=#\-,(\"'])*)?$",
    re.I,
)


def acn_ok(s):
    d = [int(c) for c in s if c.isdigit()]
    return len(d) == 9 and (10 - sum(a * b for a, b in zip(d[:8], W)) % 10) % 10 == d[8]


def stress(texts, rules):
    """Replace every nine-digit TFN positive / lookalike by an ACN-valid number (same layout); count what each
    rule reports AT THE REPLACED POSITIONS (so only those can be false positives)."""
    import random

    rng = random.Random(20261112)
    spans = {}
    with open(os.path.join(HERE, "corpus", "gold.jsonl"), encoding="utf-8") as f:
        for line in f:
            d = json.loads(line)
            sp = [(e["start"], e["end"]) for e in d["entities"] if e["type"] == "AU_TFN"]
            sp += [(n["start"], n["end"]) for n in d["negatives"] if n["category"] == "tfn_lookalike_9_digits"]
            if sp:
                spans[d["id"]] = sorted(sp)
    fp = {k: 0 for k in rules}
    total = 0
    stressed_texts, stressed_spans = dict(texts), {}
    for doc, sps in spans.items():
        t, out, last, shift = texts[doc], [], 0, 0
        new_pos = []
        for s, e in sps:
            old = t[s:e]
            body = "".join(rng.choice("0123456789") for _ in range(8))
            d9 = body + str((10 - sum(int(c) * w for c, w in zip(body, W)) % 10) % 10)
            if old.count(" ") == 2:
                new = f"{d9[:3]} {d9[3:6]} {d9[6:]}"
            elif old.count("-") == 2:
                new = f"{d9[:3]}-{d9[3:6]}-{d9[6:]}"
            else:
                new = d9
            out.append(t[last:s])
            new_pos.append((sum(len(x) for x in out), sum(len(x) for x in out) + len(new)))
            out.append(new)
            last = e
        out.append(t[last:])
        stressed = "".join(out)
        stressed_texts[doc], stressed_spans[doc] = stressed, new_pos
        for s2, e2 in new_pos:
            total += 1
            m = CAND.fullmatch(stressed[s2:e2])
            for name, rule in rules.items():
                # the replaced number is a standalone candidate unless a neighbour makes it part of a longer group
                if m and CAND.search(stressed[max(0, s2 - 2) : e2 + 2]) and rule(stressed, s2, e2):
                    fp[name] += 1
    return total, fp, stressed_texts, stressed_spans


def main():
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("--write-stress", help="write the stressed corpus (JSONL id/text) for the Rust runner")
    ap.add_argument("--check-stress", help="terredactal findings JSONL of the stressed corpus: count AU_ACN on the replaced numbers")
    ap.add_argument("--check-stress-presidio", help="run_presidio.py .gz of the stressed corpus: count AU_ACN on the replaced numbers")
    args = ap.parse_args()
    texts = {}
    with open(os.path.join(HERE, "corpus", "corpus.jsonl"), encoding="utf-8") as f:
        for line in f:
            d = json.loads(line)
            texts[d["id"]] = d["text"]
    gold, neg, other = {}, {}, {}
    with open(os.path.join(HERE, "corpus", "gold.jsonl"), encoding="utf-8") as f:
        for line in f:
            d = json.loads(line)
            gold[d["id"]] = {(e["start"], e["end"]) for e in d["entities"] if e["type"] == "AU_ACN"}
            other[d["id"]] = [(e["type"], e["start"], e["end"]) for e in d["entities"] if e["type"] != "AU_ACN"]
            neg[d["id"]] = [(n["category"], n["start"], n["end"]) for n in d["negatives"]]
    n_gold = sum(len(v) for v in gold.values())
    rules = {
        "none": lambda t, s, e: True,
        "window": lambda t, s, e: bool(KW.search(t[max(0, s - 40) : e + 40].lower())),
        "before": lambda t, s, e: bool(BEFORE.search(t[max(0, s - 48) : s])),
    }
    out = ["| rule | reported | TP | FP | recall | precision | FP overlapping (type or negative category) |", "|---|---|---|---|---|---|---|"]
    for name, rule in rules.items():
        tp = fp = 0
        fp_what = {}
        for doc, t in texts.items():
            for m in CAND.finditer(t):
                s, e = m.start(1), m.end(1)
                if not acn_ok(m.group(1)) or not rule(t, s, e):
                    continue
                if (s, e) in gold[doc]:
                    tp += 1
                else:
                    fp += 1
                    what = next((c for c, ns, ne in neg[doc] if min(e, ne) > max(s, ns)), None) or next(
                        (c for c, ns, ne in other[doc] if min(e, ne) > max(s, ns)), "no gold/negative span"
                    )
                    fp_what[what] = fp_what.get(what, 0) + 1
        rep = tp + fp
        out.append(
            f"| {name} | {rep} | {tp} | {fp} | {tp / n_gold:.3f} | {tp / rep if rep else 0:.3f} | "
            f"{', '.join(f'{k} {v}' for k, v in sorted(fp_what.items())) or '-'} |"
        )
    print(f"gold AU_ACN spans: {n_gold}\n")
    print("\n".join(out))
    total, fp, st_texts, st_spans = stress(texts, rules)
    if args.write_stress:
        with open(args.write_stress, "w", encoding="utf-8", newline="\n") as f:
            for doc, t in st_texts.items():
                f.write(json.dumps({"id": doc, "text": t}, ensure_ascii=False) + "\n")
    if args.check_stress:
        hit = 0
        with open(args.check_stress, encoding="utf-8") as f:
            for line in f:
                d = json.loads(line)
                if d["id"] not in st_spans:
                    continue
                b2c, bi = {}, 0
                for cp, ch in enumerate(st_texts[d["id"]]):
                    b2c[bi] = cp
                    bi += len(ch.encode("utf-8"))
                b2c[bi] = len(st_texts[d["id"]])
                acn = [(b2c[x["start"]], b2c[x["end"]]) for x in d["findings"] if x["type"] == "AU_ACN"]
                hit += sum(1 for s2, e2 in st_spans[d["id"]] if any(min(e2, e) > max(s2, s) for s, e in acn))
        print(f"\nRust recogniser on the stressed corpus ({args.check_stress}): AU_ACN reported on {hit} of {total} replaced numbers")
    if args.check_stress_presidio:
        import gzip

        hit = 0
        with gzip.open(args.check_stress_presidio, "rt", encoding="utf-8") as f:
            for line in f:
                d = json.loads(line)
                if d["id"] not in st_spans:
                    continue
                acn = [(s, e) for t, s, e, _ in d["resolved"]["0.0"] if t == "AU_ACN"]
                hit += sum(1 for s2, e2 in st_spans[d["id"]] if any(min(e2, e) > max(s2, s) for s, e in acn))
        print(f"\nPresidio (AU_ACN recogniser, threshold 0.0) on the stressed corpus ({args.check_stress_presidio}): AU_ACN reported on {hit} of {total} replaced numbers")
    print(f"\nStress: {total} nine-digit TFN / lookalike numbers replaced by ACN-valid ones; false positives per rule:\n")
    print("| rule | false positives | of |\n|---|---|---|")
    for name in rules:
        print(f"| {name} | {fp[name]} | {total} |")


if __name__ == "__main__":
    main()
