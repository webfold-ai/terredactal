#!/usr/bin/env python3
"""Type-agnostic scorer for a detector that emits one type for everything (the resonance web: `SECRET`).

    python3 resonance_score.py --gold corpus/gold.jsonl --corpus corpus/corpus.jsonl \
        --findings FINDINGS.jsonl --out-md resonance.md --out-json resonance.json

Every prediction counts for every gold type: a gold span is found when a prediction covers at least
half of it (relaxed, as in score.py: greedy one-to-one on the overlap ratio), and a prediction is
right when it overlaps a gold span of any type by at least one code point. Hard negatives are the
corpus's lookalike spans (score.py's definition): a prediction overlapping one is a false positive
on that negative. Precision here therefore has the same denominator as the number of spans the
service would redact. Offsets in the findings are UTF-8 bytes and are converted here, as score.py
does for terredactal output.
"""

import argparse
import json
from collections import Counter, defaultdict

import score


def match(gold_spans, pred_spans):
    """Greedy one-to-one: each gold span to the prediction that covers most of it (>= 50 %)."""
    cands = []
    for gi, (gs, ge) in enumerate(gold_spans):
        glen = ge - gs
        for pi, (ps, pe) in enumerate(pred_spans):
            ov = min(ge, pe) - max(gs, ps)
            if ov > 0 and 2 * ov >= glen:
                cands.append((-(ov / glen), -ov, gi, pi))
    cands.sort()
    used_g, used_p = set(), set()
    for _, _, gi, pi in cands:
        if gi in used_g or pi in used_p:
            continue
        used_g.add(gi)
        used_p.add(pi)
    return used_g


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--gold", required=True)
    ap.add_argument("--corpus", required=True)
    ap.add_argument("--findings", required=True)
    ap.add_argument("--label", default="resonance")
    ap.add_argument("--out-md", required=True)
    ap.add_argument("--out-json", required=True)
    args = ap.parse_args()

    gold, neg = score.load_gold(args.gold)
    texts = score.load_texts(args.corpus)
    preds = score.load_terredactal(args.findings, texts)
    score.check_inventory(args.label, preds, ["SECRET"])

    n_gold = n_pred = n_gold_found = n_pred_right = 0
    per_type = defaultdict(lambda: [0, 0])  # type -> [found, gold]
    neg_fp = 0
    neg_fp_by_cat = Counter()
    n_pred_chars = n_gold_chars = 0
    for doc_id, golds in gold.items():
        types = [t for t, _, _ in golds]
        gspans = [(s, e) for _, s, e in golds]
        pspans = [(s, e) for _, s, e in preds.get(doc_id, [])]
        n_gold += len(gspans)
        n_pred += len(pspans)
        n_gold_chars += sum(e - s for s, e in gspans)
        n_pred_chars += sum(e - s for s, e in pspans)
        found = match(gspans, pspans)
        n_gold_found += len(found)
        for gi in found:
            per_type[types[gi]][0] += 1
        for t in types:
            per_type[t][1] += 1
        spans_neg = neg.get(doc_id, [])
        for ps, pe in pspans:
            if any(min(pe, ge) - max(ps, gs) > 0 for gs, ge in gspans):
                n_pred_right += 1
            hit = [c for c, ns, ne in spans_neg if min(pe, ne) - max(ps, ns) > 0]
            if hit:
                neg_fp += 1
                neg_fp_by_cat[hit[0]] += 1

    recall = n_gold_found / n_gold if n_gold else 0.0
    precision = n_pred_right / n_pred if n_pred else 0.0
    f1 = 2 * precision * recall / (precision + recall) if precision + recall else 0.0
    emitted = sorted(score.native_types(preds))
    out = {
        "label": args.label,
        "docs": len(gold),
        "emitted_types": emitted,
        "gold_spans": n_gold,
        "predictions": n_pred,
        "gold_found_relaxed": n_gold_found,
        "predictions_overlapping_gold": n_pred_right,
        "recall": recall,
        "precision": precision,
        "f1": f1,
        "hard_negative_fp": neg_fp,
        "hard_negative_fp_by_category": dict(sorted(neg_fp_by_cat.items())),
        "redacted_chars": n_pred_chars,
        "gold_chars": n_gold_chars,
        "per_type": {t: {"found": v[0], "gold": v[1], "recall": v[0] / v[1] if v[1] else 0.0}
                     for t, v in sorted(per_type.items())},
    }
    lines = [
        f"# {args.label}: type-agnostic scores ({len(gold)} documents)",
        "",
        "A gold span is found when a prediction covers at least half of it; a prediction is right when it overlaps a gold span of any type.",
        "",
        "| predictions | gold spans | gold found (recall) | predictions overlapping gold (precision) | F1 | hard-negative FP | redacted chars / gold chars |",
        "|---|---|---|---|---|---|---|",
        f"| {n_pred:,} | {n_gold:,} | {n_gold_found:,} ({recall:.3f}) | {n_pred_right:,} ({precision:.3f}) | {f1:.3f} | {neg_fp:,} | {n_pred_chars:,} / {n_gold_chars:,} |",
        "",
        "Hard-negative false positives by category: "
        + (", ".join(f"{k} {v}" for k, v in sorted(neg_fp_by_cat.items())) or "none"),
        "",
        "## Recall per gold type",
        "",
        "| type | gold | found | recall |",
        "|---|---|---|---|",
    ]
    for t, v in sorted(per_type.items()):
        lines.append(f"| {t} | {v[1]:,} | {v[0]:,} | {v[0] / v[1]:.3f} |" if v[1] else f"| {t} | 0 | 0 | - |")
    lines.append("")
    with open(args.out_md, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))
    with open(args.out_json, "w", encoding="utf-8", newline="\n") as f:
        json.dump(out, f, indent=2)
        f.write("\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
